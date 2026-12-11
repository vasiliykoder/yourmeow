// build notifications: a desktop alert when a build ends, so a long build can run behind another
// window. the system tools are best effort, a missing notifier never fails a build.

use crate::settings::Settings;
use eframe::egui;

// quote text for a shell-free system notifier argument, or for the small apple and powershell scripts
fn quote(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ")
}

fn spawn(program: &str, args: &[String]) {
    // a notification is a courtesy: a failure is silent, and the child is left to the system
    let _ = std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

fn linux(title: &str, body: &str) {
    spawn(
        "notify-send",
        &["-a".into(), "yourmeow".into(), "-u".into(), "normal".into(), "-t".into(), "7000".into(), title.into(), body.into()],
    );
}

fn macos(title: &str, body: &str, sound: bool) {
    let sound = if sound { " sound name \"Glass\"" } else { "" };
    let script = format!("display notification \"{}\" with title \"{}\"{}", quote(body), quote(title), sound);
    spawn("osascript", &["-e".into(), script]);
}

fn windows(title: &str, body: &str) {
    // the toast goes through WinRT, which every supported Windows has
    let script = format!(
        "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime] > $null; \
         $template = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
         $text = $template.GetElementsByTagName('text'); \
         $text.Item(0).AppendChild($template.CreateTextNode('{}')) > $null; \
         $text.Item(1).AppendChild($template.CreateTextNode('{}')) > $null; \
         $toast = [Windows.UI.Notifications.ToastNotification]::new($template); \
         [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('yourmeow').Show($toast);",
        quote(title),
        quote(body)
    );
    spawn("powershell", &["-NoProfile".into(), "-NonInteractive".into(), "-Command".into(), script]);
}

fn sound() {
    if cfg!(target_os = "linux") {
        for (program, args) in [
            ("canberra-gtk-play", vec!["-i".to_string(), "complete".to_string()]),
            ("paplay", vec!["/usr/share/sounds/freedesktop/stereo/complete.oga".to_string()]),
        ] {
            let found = std::process::Command::new(program).arg("--version").output().is_ok();
            if found {
                spawn(program, &args);
                return;
            }
        }
        // every terminal understands the bell, whether anybody hears it is up to the desktop
        eprint!("\x07");
    } else if cfg!(target_os = "macos") {
        spawn("afplay", &["/System/Library/Sounds/Glass.aiff".into()]);
    } else if cfg!(target_os = "windows") {
        let script = "[console]::beep(880, 140); [console]::beep(1174, 180)";
        spawn("powershell", &["-NoProfile".into(), "-NonInteractive".into(), "-Command".into(), script.into()]);
    }
}

// title and body of the alert for an outcome
pub fn finished(ctx: &egui::Context, settings: &Settings, scheme: &str, ok: bool, stopped: bool, errors: usize, warnings: usize, secs: f64) {
    let (title, body) = if stopped {
        ("Build stopped".to_string(), format!("{scheme} stopped after {secs:.1}s"))
    } else if ok {
        let mut body = format!("{scheme} built in {secs:.1}s");
        if warnings > 0 {
            body.push_str(&format!(" · {} warning{}", warnings, if warnings == 1 { "" } else { "s" }));
        }
        ("Build succeeded".to_string(), body)
    } else {
        let mut body = format!("{scheme} failed after {secs:.1}s");
        if errors > 0 {
            body.push_str(&format!(" · {} error{}", errors, if errors == 1 { "" } else { "s" }));
        }
        ("Build failed".to_string(), body)
    };
    let attention = if ok && !stopped {
        egui::UserAttentionType::Informational
    } else {
        egui::UserAttentionType::Critical
    };
    ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(attention));
    if !settings.notify_on_build {
        return;
    }
    if cfg!(target_os = "linux") {
        linux(&title, &body);
    } else if cfg!(target_os = "macos") {
        macos(&title, &body, settings.notify_sound);
    } else if cfg!(target_os = "windows") {
        windows(&title, &body);
    }
    if settings.notify_sound {
        sound();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_keep_the_system_scripts_in_one_piece() {
        assert_eq!(quote("a \"b\" c"), "a \\\"b\\\" c");
        assert_eq!(quote("one\ntwo"), "one two");
        assert_eq!(quote("back\\slash"), "back\\\\slash");
    }
}
