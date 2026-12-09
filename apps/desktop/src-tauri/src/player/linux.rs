//! Linux: libmpv renders through its OpenGL render API into a `GtkGLArea`
//! placed beneath the WebKitGTK webview in a `GtkOverlay`.
//!
//! Passing the window to mpv with `wid` was tried first: mpv then draws its
//! own X11 surface on top of the webview and hides the interface.

use std::{
    cell::RefCell,
    ffi::c_void,
    sync::{Arc, OnceLock},
};

use gtk::{glib, prelude::*};
use libmpv2::{
    Mpv,
    render::{OpenGLInitParams, RenderContext, RenderParam, RenderParamApiType},
};
use tauri::WebviewWindow;

thread_local! {
    /// The GL area mpv draws into. GTK widgets live on the main thread only.
    static AREA: RefCell<Option<gtk::GLArea>> = const { RefCell::new(None) };
    /// The render context, created once the GL area has a GL context.
    static RENDER: RefCell<Option<RenderContext<'static>>> = const { RefCell::new(None) };
}

const GL_DRAW_FRAMEBUFFER_BINDING: u32 = 0x8CA6;

/// Looks up OpenGL functions through GLX on X11 and through EGL elsewhere.
fn get_proc_address(is_x11: &bool, name: &str) -> *mut c_void {
    let (library, loader) = if *is_x11 {
        (c"libGL.so.1", c"glXGetProcAddressARB")
    } else {
        (c"libEGL.so.1", c"eglGetProcAddress")
    };
    let Ok(name) = std::ffi::CString::new(name) else {
        return std::ptr::null_mut();
    };
    // SAFETY: both loaders take a NUL-terminated name and return a function
    // pointer or null. The library stays loaded for the life of the process.
    unsafe {
        let handle = libc::dlopen(library.as_ptr(), libc::RTLD_LAZY | libc::RTLD_GLOBAL);
        if handle.is_null() {
            return std::ptr::null_mut();
        }
        let loader = libc::dlsym(handle, loader.as_ptr());
        if loader.is_null() {
            return std::ptr::null_mut();
        }
        let loader: extern "C" fn(*const libc::c_char) -> *mut c_void = std::mem::transmute(loader);
        loader(name.as_ptr())
    }
}

/// Returns the framebuffer GTK bound for this frame.
fn current_framebuffer(is_x11: bool) -> i32 {
    // Resolved once: this runs for every frame. The address is stored as a
    // `usize` because raw pointers are not `Sync`.
    static GL_GET_INTEGERV: OnceLock<usize> = OnceLock::new();
    let ptr = *GL_GET_INTEGERV.get_or_init(|| get_proc_address(&is_x11, "glGetIntegerv") as usize)
        as *mut c_void;
    if ptr.is_null() {
        return 0;
    }
    // SAFETY: glGetIntegerv has this signature, and GTK made the context current.
    unsafe {
        let gl_get_integerv: extern "C" fn(u32, *mut i32) = std::mem::transmute(ptr);
        let mut fbo = 0;
        gl_get_integerv(GL_DRAW_FRAMEBUFFER_BINDING, &mut fbo);
        fbo
    }
}

/// Moves the webview into an overlay above a GL area that mpv renders into.
pub fn attach(window: &WebviewWindow, mpv: Arc<Mpv>) -> Result<(), String> {
    let vbox = window.default_vbox().map_err(|e| e.to_string())?;
    let webview = vbox
        .children()
        .into_iter()
        .next()
        .ok_or("the webview is not in the window yet")?;

    let area = gtk::GLArea::new();
    // Keyboard focus and screen readers must stay in the webview (#43).
    area.set_can_focus(false);
    let is_x11 = area.display().type_().name() == "GdkX11Display";

    area.connect_realize(move |area| {
        area.make_current();
        if let Some(error) = area.error() {
            eprintln!("GL area could not be realized: {error}");
            return;
        }
        // SAFETY: the render context is dropped in `detach` (or on unrealize)
        // before the last reference to `mpv` goes away.
        let mpv: &'static Mpv = unsafe { &*Arc::as_ptr(&mpv) };
        let render = mpv.create_render_context([
            RenderParam::ApiType(RenderParamApiType::OpenGl),
            RenderParam::InitParams(OpenGLInitParams {
                get_proc_address,
                ctx: is_x11,
            }),
        ]);
        match render {
            Ok(mut render) => {
                // Called from an mpv thread: hop to the main thread to redraw.
                render.set_update_callback(|| {
                    glib::idle_add_once(|| {
                        AREA.with(|area| {
                            if let Some(area) = area.borrow().as_ref() {
                                area.queue_render();
                            }
                        });
                    });
                });
                RENDER.with(|slot| *slot.borrow_mut() = Some(render));
            }
            Err(error) => eprintln!("mpv render context failed: {error}"),
        }
    });

    area.connect_render(move |area, _context| {
        RENDER.with(|render| {
            if let Some(render) = render.borrow().as_ref() {
                let scale = area.scale_factor();
                let width = area.allocated_width() * scale;
                let height = area.allocated_height() * scale;
                let fbo = current_framebuffer(is_x11);
                if let Err(error) = render.render::<bool>(fbo, width, height, true) {
                    eprintln!("mpv render failed: {error}");
                }
            }
        });
        glib::Propagation::Stop
    });

    area.connect_unrealize(|area| {
        area.make_current();
        RENDER.with(|render| render.borrow_mut().take());
    });

    AREA.with(|slot| *slot.borrow_mut() = Some(area.clone()));

    // Signals are connected first: the window already exists, so showing the
    // overlay realizes the GL area immediately.
    let overlay = gtk::Overlay::new();
    vbox.remove(&webview);
    overlay.add(&area);
    overlay.add_overlay(&webview);
    vbox.pack_start(&overlay, true, true, 0);
    overlay.show_all();
    Ok(())
}

/// Frees the render context while its GL context still exists.
pub fn detach() {
    AREA.with(|area| {
        if let Some(area) = area.borrow().as_ref() {
            // Once unrealized, GTK has already freed the render context.
            if area.is_realized() {
                area.make_current();
            }
        }
    });
    RENDER.with(|render| render.borrow_mut().take());
}
