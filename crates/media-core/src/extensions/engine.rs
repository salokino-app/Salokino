//! The guest ABI on Wasmtime: one new instance for each call.
use super::{Failure, Limits, Loaded, Shared, host};
use serde_json::{Value, json};
use std::{
    sync::{Arc, atomic::Ordering::SeqCst},
    thread,
    time::{Duration, Instant},
};
use wasmtime::{Caller, Config, Linker, ResourceLimiter, Store, Trap, TypedFunc, UpdateDeadline};

pub(super) use wasmtime::Module;

const ABI_VERSION: i32 = 1;
/// How often a running guest is checked against its deadline and cancellation.
const TICK: Duration = Duration::from_millis(10);
const TABLE_ELEMENTS: usize = 100_000;

struct Memory {
    limit: usize,
    exceeded: bool,
}

impl ResourceLimiter for Memory {
    fn memory_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        self.exceeded |= desired > self.limit;
        Ok(desired <= self.limit)
    }

    fn table_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        self.exceeded |= desired > TABLE_ELEMENTS;
        Ok(desired <= TABLE_ELEMENTS)
    }

    fn instances(&self) -> usize {
        1
    }

    fn memories(&self) -> usize {
        1
    }

    fn tables(&self) -> usize {
        4
    }
}

struct State {
    memory: Memory,
    deadline: Instant,
    host: Option<host::Context>,
    message_bytes: usize,
    allocating: bool,
}

pub(super) struct Engine(wasmtime::Engine);

impl Engine {
    pub fn new() -> Result<Self, String> {
        let mut config = Config::new();
        config.epoch_interruption(true);
        let engine = wasmtime::Engine::new(&config).map_err(|e| e.to_string())?;
        let weak = engine.weak();
        thread::Builder::new()
            .name("extension-clock".into())
            .spawn(move || {
                while let Some(engine) = weak.upgrade() {
                    engine.increment_epoch();
                    drop(engine);
                    thread::sleep(TICK);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self(engine))
    }

    /// Compiles a binary module and checks that it speaks this ABI.
    pub fn compile(&self, bytes: &[u8], limits: &Limits) -> Result<Module, String> {
        let module = Module::from_binary(&self.0, bytes).map_err(|e| format!("{e:#}"))?;
        for import in module.imports() {
            if (import.module(), import.name()) != ("salokino", "host") {
                return Err(format!(
                    "forbidden import {}.{}",
                    import.module(),
                    import.name()
                ));
            }
        }
        let mut store = self.store(limits, None, Default::default());
        let instance = self
            .linker()
            .and_then(|linker| linker.instantiate(&mut store, &module))
            .map_err(|e| format!("{e:#}"))?;
        let version = instance
            .get_typed_func::<(), i32>(&mut store, "salokino_abi_version")
            .and_then(|version| version.call(&mut store, ()))
            .map_err(|e| format!("{e:#}"))?;
        if version != ABI_VERSION {
            return Err(format!("unsupported ABI version {version}"));
        }
        if instance.get_memory(&mut store, "memory").is_none() {
            return Err("missing export memory".into());
        }
        instance
            .get_typed_func::<u32, u32>(&mut store, "salokino_alloc")
            .and_then(|_| instance.get_typed_func::<(u32, u32), u64>(&mut store, "salokino_call"))
            .map_err(|e| format!("{e:#}"))?;
        Ok(module)
    }

    fn store(
        &self,
        limits: &Limits,
        host: Option<host::Context>,
        cancelled: Arc<std::sync::atomic::AtomicBool>,
    ) -> Store<State> {
        let deadline = Instant::now() + limits.call_time;
        let mut store = Store::new(
            &self.0,
            State {
                memory: Memory {
                    limit: limits.memory_bytes,
                    exceeded: false,
                },
                deadline,
                host,
                message_bytes: limits.message_bytes,
                allocating: false,
            },
        );
        store.limiter(|state| &mut state.memory);
        store.set_epoch_deadline(1);
        store.epoch_deadline_callback(move |_| {
            if cancelled.load(SeqCst) || Instant::now() >= deadline {
                Ok(UpdateDeadline::Interrupt)
            } else {
                Ok(UpdateDeadline::Continue(1))
            }
        });
        store
    }

    fn linker(&self) -> wasmtime::Result<Linker<State>> {
        let mut linker = Linker::new(&self.0);
        linker.func_wrap("salokino", "host", host_call)?;
        Ok(linker)
    }

    /// Returns the raw response, or why the call failed; `None` when cancelled.
    pub fn run(
        &self,
        shared: &Arc<Shared>,
        extension: &Arc<Loaded>,
        profile: i64,
        request: &Value,
    ) -> Result<Value, Option<Failure>> {
        let context = host::Context::new(shared.clone(), extension.clone(), profile);
        let mut store = self.store(&shared.limits, Some(context), extension.cancelled.clone());
        let result = self.exchange(&mut store, &extension.module, request);
        if extension.cancelled.load(SeqCst) {
            return Err(None);
        }
        result.map_err(|error| {
            let state = store.data();
            Some(if Instant::now() >= state.deadline {
                Failure::Timeout
            } else if state.memory.exceeded {
                Failure::Memory
            } else if let Some(trap) = error.downcast_ref::<Trap>() {
                Failure::Trap(trap.to_string())
            } else {
                Failure::Abi(format!("{error:#}"))
            })
        })
    }

    fn exchange(
        &self,
        store: &mut Store<State>,
        module: &Module,
        request: &Value,
    ) -> wasmtime::Result<Value> {
        let instance = self.linker()?.instantiate(&mut *store, module)?;
        let memory = instance
            .get_memory(&mut *store, "memory")
            .ok_or_else(|| wasmtime::Error::msg("missing export memory"))?;
        let alloc = instance.get_typed_func::<u32, u32>(&mut *store, "salokino_alloc")?;
        let call = instance.get_typed_func::<(u32, u32), u64>(&mut *store, "salokino_call")?;
        let bytes = serde_json::to_vec(request)?;
        let length = u32::try_from(bytes.len())?;
        let address = alloc.call(&mut *store, length)?;
        memory.write(&mut *store, address as usize, &bytes)?;
        let packed = call.call(&mut *store, (address, length))?;
        let limit = store.data().message_bytes;
        let response = slice(
            memory.data(&*store),
            (packed >> 32) as u32,
            packed as u32,
            limit,
        )?;
        Ok(serde_json::from_slice(response)?)
    }
}

fn slice(memory: &[u8], address: u32, length: u32, limit: usize) -> wasmtime::Result<&[u8]> {
    let (start, length) = (address as usize, length as usize);
    if length > limit {
        return Err(wasmtime::Error::msg("message too large"));
    }
    start
        .checked_add(length)
        .and_then(|end| memory.get(start..end))
        .ok_or_else(|| wasmtime::Error::msg("message outside memory"))
}

/// The `salokino.host` import.
fn host_call(mut caller: Caller<'_, State>, address: u32, length: u32) -> wasmtime::Result<u64> {
    // Refuses calls from `salokino_alloc`, which would recurse, and from the
    // version check, which runs without a context.
    if caller.data().allocating || caller.data().host.is_none() {
        return Err(wasmtime::Error::msg("host call not allowed here"));
    }
    let memory = caller
        .get_export("memory")
        .and_then(|export| export.into_memory())
        .ok_or_else(|| wasmtime::Error::msg("missing export memory"))?;
    let limit = caller.data().message_bytes;
    let (data, state) = memory.data_and_store_mut(&mut caller);
    let request = slice(data, address, length, limit)?;
    let deadline = state.deadline;
    let response = match state.host.as_mut() {
        Some(host) => host.handle(request, deadline),
        None => return Err(wasmtime::Error::msg("host call not allowed here")),
    };
    let mut bytes = serde_json::to_vec(&response)?;
    if bytes.len() > limit {
        bytes = serde_json::to_vec(&json!({
            "error": {"code": "limit-exceeded", "message": "response too large"}
        }))?;
    }
    if Instant::now() >= deadline {
        return Err(Trap::Interrupt.into());
    }
    let alloc: TypedFunc<u32, u32> = caller
        .get_export("salokino_alloc")
        .and_then(|export| export.into_func())
        .ok_or_else(|| wasmtime::Error::msg("missing export salokino_alloc"))?
        .typed(&caller)?;
    let length = u32::try_from(bytes.len())?;
    caller.data_mut().allocating = true;
    let address = alloc.call(&mut caller, length);
    caller.data_mut().allocating = false;
    let address = address?;
    memory.write(&mut caller, address as usize, &bytes)?;
    Ok(u64::from(address) << 32 | u64::from(length))
}
