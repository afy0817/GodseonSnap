use crate::capture::{DelayedTarget, FullscreenScope};
use crate::settings::normalize_delay_seconds;
use tauri::Url;

pub const URL_SCHEME: &str = "godseonsnap";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeepLinkAction {
    Open,
    OpenSettings,
    CaptureRegion,
    CaptureWindow,
    CaptureFullscreen(FullscreenScope),
    RecaptureLastRegion,
    DelayedCapture {
        seconds: u32,
        target: DelayedTarget,
    },
    LoadClipboard,
    RecordRegion,
    RecordFullscreen,
    RecordWindow,
    RecordTogglePause,
    RecordStop,
}

pub fn has_deep_link_arg(args: &[String]) -> bool {
    let prefix = format!("{URL_SCHEME}://");
    args.iter()
        .any(|arg| arg.trim().to_ascii_lowercase().starts_with(&prefix))
}

fn parse_fullscreen_scope(value: Option<&str>) -> FullscreenScope {
    match value
        .unwrap_or("current")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "all" | "all-monitors" | "all_monitors" => FullscreenScope::AllMonitors,
        _ => FullscreenScope::CurrentMonitor,
    }
}

fn parse_delayed_target(value: Option<&str>) -> DelayedTarget {
    match value
        .unwrap_or("region")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "window" => DelayedTarget::Window,
        "current" | "fullscreen" | "current-monitor" | "current_monitor" => {
            DelayedTarget::CurrentMonitor
        }
        "all" | "all-monitors" | "all_monitors" => DelayedTarget::AllMonitors,
        _ => DelayedTarget::Region,
    }
}

pub fn parse_deep_link(raw: &str, default_delay_seconds: u32) -> Result<DeepLinkAction, String> {
    let url = Url::parse(raw.trim()).map_err(|err| format!("Invalid URL '{raw}': {err}"))?;
    if !url.scheme().eq_ignore_ascii_case(URL_SCHEME) {
        return Err(format!("Unsupported URL scheme '{}'", url.scheme()));
    }

    let mut segments: Vec<String> = Vec::new();
    if let Some(host) = url.host_str()
        && !host.is_empty()
    {
        segments.push(host.to_ascii_lowercase());
    }
    for segment in url.path().split('/').filter(|part| !part.is_empty()) {
        segments.push(segment.to_ascii_lowercase());
    }

    let query_value = |key: &str| -> Option<String> {
        url.query_pairs()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.into_owned())
    };

    let route: Vec<&str> = segments.iter().map(String::as_str).collect();
    match route.as_slice() {
        [] | ["open"] => Ok(DeepLinkAction::Open),
        ["settings"] => Ok(DeepLinkAction::OpenSettings),
        ["region"] | ["capture", "region"] => Ok(DeepLinkAction::CaptureRegion),
        ["window"] | ["capture", "window"] => Ok(DeepLinkAction::CaptureWindow),
        ["fullscreen"] | ["capture", "fullscreen"] => Ok(DeepLinkAction::CaptureFullscreen(
            parse_fullscreen_scope(query_value("scope").as_deref()),
        )),
        ["all-monitors"]
        | ["all_monitors"]
        | ["capture", "all-monitors"]
        | ["capture", "all_monitors"] => {
            Ok(DeepLinkAction::CaptureFullscreen(FullscreenScope::AllMonitors))
        }
        ["last-region"]
        | ["last_region"]
        | ["capture", "last-region"]
        | ["capture", "last_region"] => Ok(DeepLinkAction::RecaptureLastRegion),
        ["delay"] | ["delayed"] | ["capture", "delay"] | ["capture", "delayed"] => {
            let requested_seconds = query_value("seconds")
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(default_delay_seconds);
            let seconds = normalize_delay_seconds(requested_seconds);
            let target = parse_delayed_target(query_value("target").as_deref());
            Ok(DeepLinkAction::DelayedCapture { seconds, target })
        }
        ["clipboard"] | ["capture", "clipboard"] => Ok(DeepLinkAction::LoadClipboard),
        ["record", "region"] => Ok(DeepLinkAction::RecordRegion),
        ["record", "fullscreen"] => Ok(DeepLinkAction::RecordFullscreen),
        ["record", "window"] => Ok(DeepLinkAction::RecordWindow),
        ["record", "pause"] => Ok(DeepLinkAction::RecordTogglePause),
        ["record", "stop"] => Ok(DeepLinkAction::RecordStop),
        _ => Err(format!("Unknown Godseon Snap URL action: '{raw}'")),
    }
}

#[cfg(test)]
mod tests {
    use super::{has_deep_link_arg, parse_deep_link, DeepLinkAction};
    use crate::capture::{DelayedTarget, FullscreenScope};

    #[test]
    fn parses_capture_and_utility_routes() {
        assert_eq!(parse_deep_link("godseonsnap://", 3), Ok(DeepLinkAction::Open));
        assert_eq!(
            parse_deep_link("godseonsnap://open", 3),
            Ok(DeepLinkAction::Open)
        );
        assert_eq!(
            parse_deep_link("godseonsnap://settings", 3),
            Ok(DeepLinkAction::OpenSettings)
        );
        assert_eq!(
            parse_deep_link("godseonsnap://capture/region", 3),
            Ok(DeepLinkAction::CaptureRegion)
        );
        assert_eq!(
            parse_deep_link("godseonsnap://region", 3),
            Ok(DeepLinkAction::CaptureRegion)
        );
        assert_eq!(
            parse_deep_link("godseonsnap://capture/window", 3),
            Ok(DeepLinkAction::CaptureWindow)
        );
        assert_eq!(
            parse_deep_link("godseonsnap://capture/fullscreen", 3),
            Ok(DeepLinkAction::CaptureFullscreen(
                FullscreenScope::CurrentMonitor
            ))
        );
        assert_eq!(
            parse_deep_link("godseonsnap://capture/fullscreen?scope=all", 3),
            Ok(DeepLinkAction::CaptureFullscreen(
                FullscreenScope::AllMonitors
            ))
        );
        assert_eq!(
            parse_deep_link("godseonsnap://capture/all-monitors", 3),
            Ok(DeepLinkAction::CaptureFullscreen(
                FullscreenScope::AllMonitors
            ))
        );
        assert_eq!(
            parse_deep_link("godseonsnap://capture/last-region", 3),
            Ok(DeepLinkAction::RecaptureLastRegion)
        );
        assert_eq!(
            parse_deep_link("godseonsnap://clipboard", 3),
            Ok(DeepLinkAction::LoadClipboard)
        );
    }

    #[test]
    fn parses_delay_and_recording_routes() {
        assert_eq!(
            parse_deep_link("godseonsnap://capture/delay?seconds=5&target=window", 3),
            Ok(DeepLinkAction::DelayedCapture {
                seconds: 5,
                target: DelayedTarget::Window,
            })
        );
        assert_eq!(
            parse_deep_link("godseonsnap://delay", 10),
            Ok(DeepLinkAction::DelayedCapture {
                seconds: 10,
                target: DelayedTarget::Region,
            })
        );
        assert_eq!(
            parse_deep_link("godseonsnap://record/region", 3),
            Ok(DeepLinkAction::RecordRegion)
        );
        assert_eq!(
            parse_deep_link("godseonsnap://record/fullscreen", 3),
            Ok(DeepLinkAction::RecordFullscreen)
        );
        assert_eq!(
            parse_deep_link("godseonsnap://record/window", 3),
            Ok(DeepLinkAction::RecordWindow)
        );
        assert_eq!(
            parse_deep_link("godseonsnap://record/pause", 3),
            Ok(DeepLinkAction::RecordTogglePause)
        );
        assert_eq!(
            parse_deep_link("godseonsnap://record/stop", 3),
            Ok(DeepLinkAction::RecordStop)
        );
    }

    #[test]
    fn rejects_invalid_scheme_or_route() {
        assert!(parse_deep_link("https://example.com/region", 3).is_err());
        assert!(parse_deep_link("godseonsnap://unknown/action", 3).is_err());
    }

    #[test]
    fn detects_deep_link_in_single_instance_args() {
        assert!(has_deep_link_arg(&[
            "GodseonSnap.exe".to_string(),
            "GODSEONSNAP://capture/region".to_string()
        ]));
        assert!(!has_deep_link_arg(&["GodseonSnap.exe".to_string()]));
    }
}
