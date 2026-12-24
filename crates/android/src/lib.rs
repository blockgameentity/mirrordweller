//! The shared library Mirrordweller's Android app loads (`libmirrordweller_android.so`).
//!
//! It only joins Kotlin to the app in `crates/gui-rune`. Android calls, in this order:
//!
//! 1. `JNI_OnLoad`, from `rune::android_main!`: binds Rune's view and names the start function.
//! 2. `Native.initialize`, from `MainActivity.onCreate`: the private folder, TLS and notifications.
//! 3. The start function, once Rune's view is made.
#![cfg(target_os = "android")]
#![deny(unsafe_code)]

use std::path::PathBuf;
use std::sync::OnceLock;

use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{Global, JClass, JObject, JString, JValue};
use jni::{jni_sig, jni_str, EnvUnowned, JavaVM};
use vrcx_0_platform::mobile;

rune::android_main!(vrcx_0_gui_rune::launch::run_mobile);

/// The Java objects the app needs for as long as the process lives.
struct Host {
    /// The application, never an activity, which comes and goes.
    context: Global<JObject<'static>>,
    /// Looked up on a Java thread: Rust's own threads do not see the app's classes.
    notifications: Global<JClass<'static>>,
}

static HOST: OnceLock<Host> = OnceLock::new();

/// `Native.initialize(Context, String)`. Only the first call in a process does anything.
#[allow(unsafe_code)] // Exports the JNI symbol; the body is safe.
#[no_mangle]
pub extern "system" fn Java_com_vrcx_10_app_Native_initialize<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    context: JObject<'caller>,
    files_dir: JString<'caller>,
) {
    unowned
        .with_env(|env| -> jni::errors::Result<()> {
            let files_dir = PathBuf::from(files_dir.try_to_string(env)?);
            if !mobile::set_files_dir(files_dir) {
                return Ok(());
            }
            let notifications = env.find_class(jni_str!("com/vrcx_0/app/Notifications"))?;
            let host = Host {
                context: env.new_global_ref(&context)?,
                notifications: env.new_global_ref(&notifications)?,
            };
            if HOST.set(host).is_ok() {
                mobile::set_notifier(notify);
            }
            rustls_platform_verifier::android::init_with_env(env, context)
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Shows a notification from any thread. False when Android or the user does not allow it.
fn notify(title: &str, body: &str) -> bool {
    let shown = HOST.get().map(|host| {
        JavaVM::singleton()?.attach_current_thread(|env| {
            let title = env.new_string(title)?;
            let body = env.new_string(body)?;
            env.call_static_method(
                &host.notifications,
                jni_str!("show"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Z"),
                &[
                    JValue::Object(&host.context),
                    JValue::Object(&title),
                    JValue::Object(&body),
                ],
            )?
            .z()
        })
    });
    match shown {
        Some(Ok(shown)) => shown,
        Some(Err(error)) => {
            let error: jni::errors::Error = error;
            tracing::warn!(%error, "Android did not show a notification");
            false
        }
        None => false,
    }
}
