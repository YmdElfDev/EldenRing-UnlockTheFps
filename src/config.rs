use std::{fs, path::Path};

pub const DEFAULT_INI: &str = include_str!("../UnlockTheFps.ini");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub target_framerate: u32,
    pub unlock_refresh_rate: bool,
    pub fullscreen_vsync: bool,
    pub fullscreen_refresh_rate: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            target_framerate: 120,
            unlock_refresh_rate: true,
            fullscreen_vsync: true,
            fullscreen_refresh_rate: 0,
        }
    }
}

impl Config {
    pub fn load_or_create(path: &Path) -> Result<(Self, bool), String> {
        if !path.exists() {
            fs::write(path, DEFAULT_INI)
                .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
            return Ok((Self::default(), true));
        }

        let text = fs::read_to_string(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        Self::parse(&text).map(|config| (config, false))
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut config = Self::default();
        let mut section = String::new();
        let mut fullscreen_vsync_seen = false;

        for (index, original_line) in text.lines().enumerate() {
            let line_number = index + 1;
            let line = original_line
                .trim_start_matches('\u{feff}')
                .split([';', '#'])
                .next()
                .unwrap_or_default()
                .trim();

            if line.is_empty() {
                continue;
            }

            if line.starts_with('[') && line.ends_with(']') {
                section = line[1..line.len() - 1].trim().to_ascii_lowercase();
                continue;
            }

            let Some((key, value)) = line.split_once('=') else {
                return Err(format!("invalid INI syntax on line {line_number}"));
            };

            if section != "framerate" {
                continue;
            }

            match key.trim().to_ascii_lowercase().as_str() {
                "target_framerate" => {
                    let value = value.trim().parse::<u32>().map_err(|_| {
                        format!("target_framerate is not an integer on line {line_number}")
                    })?;
                    if !(10..=1000).contains(&value) {
                        return Err(format!(
                            "target_framerate must be between 10 and 1000 (line {line_number})"
                        ));
                    }
                    config.target_framerate = value;
                }
                "unlock_refresh_rate" => {
                    config.unlock_refresh_rate = parse_bool(value.trim()).ok_or_else(|| {
                        format!(
                            "unlock_refresh_rate must be 1/0 or true/false (line {line_number})"
                        )
                    })?;
                }
                "fullscreen_vsync" => {
                    config.fullscreen_vsync = parse_bool(value.trim()).ok_or_else(|| {
                        format!("fullscreen_vsync must be 1/0 or true/false (line {line_number})")
                    })?;
                    fullscreen_vsync_seen = true;
                }
                "fullscreen_refresh_rate" => {
                    let value = value.trim().parse::<u32>().map_err(|_| {
                        format!("fullscreen_refresh_rate is not an integer on line {line_number}")
                    })?;
                    if value != 0 && !(10..=1000).contains(&value) {
                        return Err(format!(
                            "fullscreen_refresh_rate must be 0 or between 10 and 1000 (line {line_number})"
                        ));
                    }
                    config.fullscreen_refresh_rate = value;
                }
                // Compatibility with 0.3.x INI files. The new key wins regardless of order.
                "disable_fullscreen_vsync" if !fullscreen_vsync_seen => {
                    let disabled = parse_bool(value.trim()).ok_or_else(|| {
                            format!(
                                "disable_fullscreen_vsync must be 1/0 or true/false (line {line_number})"
                            )
                        })?;
                    config.fullscreen_vsync = !disabled;
                }
                _ => {}
            }
        }

        Ok(config)
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_expected_values_case_insensitively() {
        let config = Config::parse(
            "\u{feff}[FrameRate]\nTARGET_FRAMERATE = 144 ; comment\nunlock_refresh_rate = false\nfullscreen_vsync = off\nfullscreen_refresh_rate = 120\n",
        )
        .unwrap();

        assert_eq!(config.target_framerate, 144);
        assert!(!config.unlock_refresh_rate);
        assert!(!config.fullscreen_vsync);
        assert_eq!(config.fullscreen_refresh_rate, 120);
    }

    #[test]
    fn rejects_out_of_range_frame_rate() {
        let error = Config::parse("[FRAMERATE]\ntarget_framerate=0").unwrap_err();
        assert!(error.contains("between 10 and 1000"));
    }

    #[test]
    fn accepts_auto_refresh_rate_and_legacy_vsync_key() {
        let config =
            Config::parse("[FRAMERATE]\nfullscreen_refresh_rate=0\ndisable_fullscreen_vsync=1")
                .unwrap();
        assert_eq!(config.fullscreen_refresh_rate, 0);
        assert!(!config.fullscreen_vsync);
    }

    #[test]
    fn new_vsync_key_wins_over_legacy_key() {
        let config =
            Config::parse("[FRAMERATE]\nfullscreen_vsync=1\ndisable_fullscreen_vsync=1").unwrap();
        assert!(config.fullscreen_vsync);
    }

    #[test]
    fn ignores_unknown_sections_and_keys() {
        let config = Config::parse(
            "[OTHER]\ntarget_framerate=30\n[FRAMERATE]\nunknown=42\ntarget_framerate=165",
        )
        .unwrap();
        assert_eq!(config.target_framerate, 165);
    }
}
