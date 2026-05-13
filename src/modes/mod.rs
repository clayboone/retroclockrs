#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Clock,
    Config,
}

impl Mode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Clock => Self::Config,
            Self::Config => Self::Clock,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mode_default_is_clock() {
        let mode: Mode = Default::default();
        assert_eq!(mode, Mode::Clock);
    }

    #[test]
    fn test_mode_toggle_clock_to_config() {
        let mode = Mode::Clock;
        assert_eq!(mode.toggle(), Mode::Config);
    }

    #[test]
    fn test_mode_toggle_config_to_clock() {
        let mode = Mode::Config;
        assert_eq!(mode.toggle(), Mode::Clock);
    }

    #[test]
    fn test_mode_toggle_is_involutory() {
        // Toggling twice should return to the original mode
        let mode = Mode::Clock;
        assert_eq!(mode.toggle().toggle(), mode);

        let mode = Mode::Config;
        assert_eq!(mode.toggle().toggle(), mode);
    }
}
