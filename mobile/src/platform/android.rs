//! Android: live numbers from /proc and /sys, battery, heat and apps through
//! Android's own Java APIs (JNI). No root, no special permissions.

use super::{AppEntry, Battery, CpuInfo, SettingsPage};
use winit::platform::android::activity::{AndroidApp, WindowManagerFlags};
use jni::objects::{JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use std::path::PathBuf;
use std::sync::OnceLock;

pub const OS_NAME: &str = "Android";
pub const CAN_LIST_APPS: bool = true;
pub const CAN_DND: bool = true;

static APP: OnceLock<AndroidApp> = OnceLock::new();

pub fn set_android_app(app: AndroidApp) {
    let _ = APP.set(app);
}

/// Runs `f` with a JNI environment and the activity. Java exceptions are cleared
/// and turned into `None`, so a missing API on an older phone never crashes the app.
fn with_env<R>(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>) -> Option<R> {
    let ctx = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    // ndk-context holds the Application; the Activity is needed for its launch intent.
    let raw = APP.get().map(|a| a.activity_as_ptr()).unwrap_or(ctx.context());
    let activity = unsafe { JObject::from_raw(raw.cast()) };
    let r = env.with_local_frame(64, |env| f(env, &activity));
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
        return None;
    }
    r.ok()
}

fn jstr<'a>(env: &mut JNIEnv<'a>, s: &str) -> jni::errors::Result<JObject<'a>> {
    Ok(env.new_string(s)?.into())
}

fn system_service<'a>(env: &mut JNIEnv<'a>, activity: &JObject, name: &str) -> jni::errors::Result<JObject<'a>> {
    let n = jstr(env, name)?;
    env.call_method(activity, "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[JValue::Object(&n)])?.l()
}

fn sdk_int() -> i32 {
    static SDK: OnceLock<i32> = OnceLock::new();
    *SDK.get_or_init(|| with_env(|env, _| env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?.i()).unwrap_or(0))
}

fn read_num(path: &str) -> Option<u64> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

pub struct Backend {
    prev_stat: Option<(u64, u64)>,
    stat_ok: bool,
}

impl Backend {
    pub fn new() -> Self {
        Backend { prev_stat: None, stat_ok: true }
    }

    pub fn cpu(&mut self) -> CpuInfo {
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
        let (mut cur, mut max, mut n) = (0u64, 0u64, 0u64);
        for i in 0..cores {
            let base = format!("/sys/devices/system/cpu/cpu{i}/cpufreq");
            if let (Some(c), Some(m)) = (read_num(&format!("{base}/scaling_cur_freq")), read_num(&format!("{base}/cpuinfo_max_freq"))) {
                cur += c;
                max = max.max(m);
                n += 1;
            }
        }
        let (cur_mhz, max_mhz, speed_pct) = if n > 0 && max >= 100_000 && cur / n >= 100_000 {
            let avg = cur / n;
            (Some((avg / 1000) as u32), Some((max / 1000) as u32), Some(avg as f32 / max as f32 * 100.0))
        } else {
            (None, None, None)
        };
        // Android 8+ hides /proc/stat from apps; use it only where it still works.
        let mut usage = None;
        if self.stat_ok {
            match std::fs::read_to_string("/proc/stat").ok().and_then(|s| {
                let l = s.lines().next()?.to_string();
                let v: Vec<u64> = l.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
                (v.len() >= 4).then(|| (v.iter().sum::<u64>(), v[3] + v.get(4).copied().unwrap_or(0)))
            }) {
                Some((total, idle)) => {
                    if let Some((pt, pi)) = self.prev_stat {
                        let dt = total.saturating_sub(pt);
                        if dt > 0 {
                            usage = Some((1.0 - idle.saturating_sub(pi) as f32 / dt as f32) * 100.0);
                        }
                    }
                    self.prev_stat = Some((total, idle));
                }
                None => self.stat_ok = false,
            }
        }
        CpuInfo { cores, usage, speed_pct, cur_mhz, max_mhz }
    }

    pub fn memory(&mut self) -> Option<(u64, u64)> {
        let s = std::fs::read_to_string("/proc/meminfo").ok()?;
        let get = |k: &str| s.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok()).map(|kb| kb * 1024);
        Some((get("MemTotal:")?, get("MemAvailable:")?))
    }

    pub fn battery(&mut self) -> Battery {
        with_env(|env, activity| {
            let action = jstr(env, "android.intent.action.BATTERY_CHANGED")?;
            let filter = env.new_object("android/content/IntentFilter", "(Ljava/lang/String;)V", &[JValue::Object(&action)])?;
            let intent = env
                .call_method(
                    activity,
                    "registerReceiver",
                    "(Landroid/content/BroadcastReceiver;Landroid/content/IntentFilter;)Landroid/content/Intent;",
                    &[JValue::Object(&JObject::null()), JValue::Object(&filter)],
                )?
                .l()?;
            let mut b = Battery::default();
            if !intent.is_null() {
                let int = |env: &mut JNIEnv, k: &str| -> jni::errors::Result<i32> {
                    let key = jstr(env, k)?;
                    env.call_method(&intent, "getIntExtra", "(Ljava/lang/String;I)I", &[JValue::Object(&key), JValue::Int(-1)])?.i()
                };
                let (level, scale, temp, status) = (int(env, "level")?, int(env, "scale")?, int(env, "temperature")?, int(env, "status")?);
                if level >= 0 && scale > 0 {
                    b.level = Some(level as f32 * 100.0 / scale as f32);
                }
                if temp > -100 && temp != -1 {
                    b.temp_c = Some(temp as f32 / 10.0);
                }
                if status > 0 {
                    b.charging = Some(status == 2 || status == 5);
                }
            }
            let pm = system_service(env, activity, "power")?;
            if !pm.is_null() {
                b.low_power = env.call_method(&pm, "isPowerSaveMode", "()Z", &[])?.z().ok();
            }
            Ok(b)
        })
        .unwrap_or_default()
    }

    pub fn thermal(&mut self) -> Option<u8> {
        if sdk_int() < 29 {
            return None;
        }
        with_env(|env, activity| {
            let pm = system_service(env, activity, "power")?;
            let s = env.call_method(&pm, "getCurrentThermalStatus", "()I", &[])?.i()?;
            Ok(s.clamp(0, 4) as u8)
        })
    }

    pub fn storage(&mut self) -> Option<(u64, u64)> {
        super::disk_space(&data_dir())
    }
}

/// A string extra from the launch intent (`adb shell am start ... --es page games`).
pub fn extra(name: &str) -> Option<String> {
    let v = extra_inner(name);
    log::info!("launch extra {name}: {v:?}");
    v
}

fn extra_inner(name: &str) -> Option<String> {
    with_env(|env, activity| {
        let intent = env.call_method(activity, "getIntent", "()Landroid/content/Intent;", &[])?.l()?;
        if intent.is_null() {
            return Ok(None);
        }
        let key = jstr(env, name)?;
        let v = env.call_method(&intent, "getStringExtra", "(Ljava/lang/String;)Ljava/lang/String;", &[JValue::Object(&key)])?.l()?;
        if v.is_null() {
            return Ok(None);
        }
        Ok(Some(env.get_string(&JString::from(v))?.into()))
    })
    .flatten()
}

/// Apps that show in the launcher, with Android's own "is a game" mark.
pub fn apps() -> Vec<AppEntry> {
    with_env(|env, activity| {
        let pm = env.call_method(activity, "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])?.l()?;
        let own = env.call_method(activity, "getPackageName", "()Ljava/lang/String;", &[])?.l()?;
        let own: String = env.get_string(&JString::from(own))?.into();
        let main = jstr(env, "android.intent.action.MAIN")?;
        let intent = env.new_object("android/content/Intent", "(Ljava/lang/String;)V", &[JValue::Object(&main)])?;
        let cat = jstr(env, "android.intent.category.LAUNCHER")?;
        env.call_method(&intent, "addCategory", "(Ljava/lang/String;)Landroid/content/Intent;", &[JValue::Object(&cat)])?;
        let list = env.call_method(&pm, "queryIntentActivities", "(Landroid/content/Intent;I)Ljava/util/List;", &[JValue::Object(&intent), JValue::Int(0)])?.l()?;
        let n = env.call_method(&list, "size", "()I", &[])?.i()?;
        let mut out: Vec<AppEntry> = Vec::new();
        for i in 0..n {
            let e = env.with_local_frame(16, |env| -> jni::errors::Result<Option<AppEntry>> {
                let ri = env.call_method(&list, "get", "(I)Ljava/lang/Object;", &[JValue::Int(i)])?.l()?;
                let label = env.call_method(&ri, "loadLabel", "(Landroid/content/pm/PackageManager;)Ljava/lang/CharSequence;", &[JValue::Object(&pm)])?.l()?;
                let label = env.call_method(&label, "toString", "()Ljava/lang/String;", &[])?.l()?;
                let label: String = env.get_string(&JString::from(label))?.into();
                let act = env.get_field(&ri, "activityInfo", "Landroid/content/pm/ActivityInfo;")?.l()?;
                let ai = env.get_field(&act, "applicationInfo", "Landroid/content/pm/ApplicationInfo;")?.l()?;
                let pkg = env.get_field(&ai, "packageName", "Ljava/lang/String;")?.l()?;
                let package: String = env.get_string(&JString::from(pkg))?.into();
                let flags = env.get_field(&ai, "flags", "I")?.i()?;
                let category = if sdk_int() >= 26 { env.get_field(&ai, "category", "I")?.i()? } else { -1 };
                // CATEGORY_GAME = 0; FLAG_IS_GAME = 1 << 25 for older games.
                let is_game = category == 0 || flags & (1 << 25) != 0;
                Ok(Some(AppEntry { label, package, is_game }))
            });
            if let Ok(Some(e)) = e {
                if e.package != own && !out.iter().any(|o| o.package == e.package) {
                    out.push(e);
                }
            }
        }
        Ok(out)
    })
    .unwrap_or_default()
}

pub fn launch(package: &str) -> Result<(), String> {
    with_env(|env, activity| {
        let pm = env.call_method(activity, "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])?.l()?;
        let p = jstr(env, package)?;
        let li = env.call_method(&pm, "getLaunchIntentForPackage", "(Ljava/lang/String;)Landroid/content/Intent;", &[JValue::Object(&p)])?.l()?;
        if li.is_null() {
            return Ok(false);
        }
        env.call_method(&li, "addFlags", "(I)Landroid/content/Intent;", &[JValue::Int(0x1000_0000)])?;
        env.call_method(activity, "startActivity", "(Landroid/content/Intent;)V", &[JValue::Object(&li)])?;
        Ok(true)
    })
    .filter(|ok| *ok)
    .map(|_| ())
    .ok_or_else(|| "Android couldn't open this app.".to_string())
}

pub fn dnd_access() -> Option<bool> {
    with_env(|env, activity| {
        let nm = system_service(env, activity, "notification")?;
        env.call_method(&nm, "isNotificationPolicyAccessGranted", "()Z", &[])?.z()
    })
}

pub fn dnd_on() -> Option<bool> {
    with_env(|env, activity| {
        let nm = system_service(env, activity, "notification")?;
        // INTERRUPTION_FILTER_ALL = 1 means Do Not Disturb is off.
        Ok(env.call_method(&nm, "getCurrentInterruptionFilter", "()I", &[])?.i()? > 1)
    })
}

pub fn set_dnd(on: bool) -> Result<(), String> {
    if dnd_access() != Some(true) {
        return Err("Allow Rust Booster to use Do Not Disturb first.".into());
    }
    with_env(|env, activity| {
        let nm = system_service(env, activity, "notification")?;
        // 2 = priority only (alarms and starred contacts still come through), 1 = all.
        env.call_method(&nm, "setInterruptionFilter", "(I)V", &[JValue::Int(if on { 2 } else { 1 })])?;
        Ok(())
    })
    .ok_or_else(|| "Android didn't let Rust Booster change Do Not Disturb.".to_string())
}

pub fn open_settings(page: SettingsPage) -> Result<(), String> {
    let action = match page {
        SettingsPage::DndAccess => "android.settings.NOTIFICATION_POLICY_ACCESS_SETTINGS",
        SettingsPage::Storage => "android.settings.INTERNAL_STORAGE_SETTINGS",
        SettingsPage::Battery => "android.intent.action.POWER_USAGE_SUMMARY",
        SettingsPage::Display => "android.settings.DISPLAY_SETTINGS",
    };
    with_env(|env, activity| {
        let a = jstr(env, action)?;
        let i = env.new_object("android/content/Intent", "(Ljava/lang/String;)V", &[JValue::Object(&a)])?;
        env.call_method(&i, "addFlags", "(I)Landroid/content/Intent;", &[JValue::Int(0x1000_0000)])?;
        env.call_method(activity, "startActivity", "(Landroid/content/Intent;)V", &[JValue::Object(&i)])?;
        Ok(())
    })
    .ok_or_else(|| "This phone doesn't have that settings page.".to_string())
}

pub fn keep_screen_on(on: bool) {
    if let Some(app) = APP.get() {
        let f = WindowManagerFlags::KEEP_SCREEN_ON;
        if on {
            app.set_window_flags(f, WindowManagerFlags::empty());
        } else {
            app.set_window_flags(WindowManagerFlags::empty(), f);
        }
    }
}

pub fn data_dir() -> PathBuf {
    APP.get().and_then(|a| a.internal_data_path()).unwrap_or_else(super::fallback_data_dir)
}
