//! Registration with the Windows DNS-SD API (`DnsServiceRegister`), answered
//! by the system's mDNS responder.

use std::{ffi::c_void, ptr, sync::mpsc, time::Duration};

use windows_sys::Win32::{
    Foundation::DNS_REQUEST_PENDING,
    NetworkManagement::Dns::{
        DNS_QUERY_REQUEST_VERSION1, DNS_SERVICE_INSTANCE, DNS_SERVICE_REGISTER_REQUEST,
        DnsServiceConstructInstance, DnsServiceDeRegister, DnsServiceFreeInstance,
        DnsServiceRegister,
    },
};

use super::{SERVICE_TYPE, Service};

/// How long a registration or removal may take before it is given up.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Keeps the service announced until dropped.
pub struct Advertiser(Option<Registration>);

struct Registration {
    request: Box<DNS_SERVICE_REGISTER_REQUEST>,
    completed: mpsc::Receiver<u32>,
    sender: *mut mpsc::Sender<u32>,
}

// SAFETY: the pointers are only used by `drop`, once, from whichever thread
// owns the advertiser; the callback only reads the sender.
unsafe impl Send for Registration {}
// SAFETY: no method takes `&self`.
unsafe impl Sync for Registration {}

unsafe extern "system" fn completion(
    status: u32,
    context: *const c_void,
    instance: *const DNS_SERVICE_INSTANCE,
) {
    // SAFETY: the context is the sender, alive until the registration is
    // dropped; the instance passed here is ours to free.
    unsafe {
        if !instance.is_null() {
            DnsServiceFreeInstance(instance);
        }
        let _ = (*context.cast::<mpsc::Sender<u32>>()).send(status);
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn register(service: &Service) -> Result<Registration, String> {
    let host = std::env::var("COMPUTERNAME").map_err(|_| "the computer has no name")?;
    let name = wide(&format!("{}.{SERVICE_TYPE}.local", service.instance));
    let host = wide(&format!("{host}.local"));
    let attributes = service.attributes();
    let keys: Vec<Vec<u16>> = attributes.iter().map(|(key, _)| wide(key)).collect();
    let values: Vec<Vec<u16>> = attributes.iter().map(|(_, value)| wide(value)).collect();
    let key_pointers: Vec<*const u16> = keys.iter().map(|key| key.as_ptr()).collect();
    let value_pointers: Vec<*const u16> = values.iter().map(|value| value.as_ptr()).collect();
    // SAFETY: every string is null terminated and outlives the call, which
    // copies them. The addresses are left to the system.
    let instance = unsafe {
        DnsServiceConstructInstance(
            name.as_ptr(),
            host.as_ptr(),
            ptr::null(),
            ptr::null(),
            service.port,
            0,
            0,
            attributes.len() as u32,
            key_pointers.as_ptr(),
            value_pointers.as_ptr(),
        )
    };
    if instance.is_null() {
        return Err("the service could not be described".into());
    }
    let (sender, completed) = mpsc::channel();
    let sender = Box::into_raw(Box::new(sender));
    let mut request = Box::new(DNS_SERVICE_REGISTER_REQUEST {
        Version: DNS_QUERY_REQUEST_VERSION1,
        InterfaceIndex: 0,
        pServiceInstance: instance,
        pRegisterCompletionCallback: Some(completion),
        pQueryContext: sender.cast(),
        ..Default::default()
    });
    // SAFETY: the request, its instance and its context live in the returned
    // registration until it is removed.
    let status = unsafe { DnsServiceRegister(&*request, ptr::null_mut()) };
    let failed = if status == DNS_REQUEST_PENDING as u32 {
        match completed.recv_timeout(TIMEOUT) {
            Ok(0) => None,
            Ok(status) => Some(status),
            // The callback may still come: keep what it reads.
            Err(_) => return Err("the registration did not complete".into()),
        }
    } else {
        Some(status)
    };
    if let Some(status) = failed {
        // SAFETY: the registration failed, nothing else holds these.
        unsafe {
            DnsServiceFreeInstance(request.pServiceInstance);
            drop(Box::from_raw(sender));
        }
        request.pServiceInstance = ptr::null_mut();
        return Err(format!("Windows error {status}"));
    }
    Ok(Registration {
        request,
        completed,
        sender,
    })
}

impl Advertiser {
    pub fn start(app: &str, tls_name: &str, port: u16) -> Self {
        let host = std::env::var("COMPUTERNAME").unwrap_or_default();
        let service = Service::new(app, &host, tls_name, port);
        match register(&service) {
            Ok(registration) => Self(Some(registration)),
            Err(error) => {
                eprintln!("the TV is not announced on the network: {error}");
                Self(None)
            }
        }
    }
}

impl Drop for Advertiser {
    fn drop(&mut self) {
        let Some(registration) = self.0.take() else {
            return;
        };
        // SAFETY: the request is the one registered. Its memory is released
        // only once the removal completed, else it is left to the process.
        unsafe {
            let status = DnsServiceDeRegister(&*registration.request, ptr::null_mut());
            if status == DNS_REQUEST_PENDING as u32
                && registration.completed.recv_timeout(TIMEOUT).is_ok()
            {
                DnsServiceFreeInstance(registration.request.pServiceInstance);
                drop(Box::from_raw(registration.sender));
            } else {
                std::mem::forget(registration.request);
            }
        }
    }
}
