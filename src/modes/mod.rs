#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Clock,
    Sidecar,
}

impl Mode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Clock => Self::Sidecar,
            Self::Sidecar => Self::Clock,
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
    fn test_mode_toggle_clock_to_sidecar() {
        let mode = Mode::Clock;
        assert_eq!(mode.toggle(), Mode::Sidecar);
    }

    #[test]
    fn test_mode_toggle_sidecar_to_clock() {
        let mode = Mode::Sidecar;
        assert_eq!(mode.toggle(), Mode::Clock);
    }

    #[test]
    fn test_mode_toggle_is_involutory() {
        let mode = Mode::Clock;
        assert_eq!(mode.toggle().toggle(), mode);

        let mode = Mode::Sidecar;
        assert_eq!(mode.toggle().toggle(), mode);
    }
}
