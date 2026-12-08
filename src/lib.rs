//! Terminal-independent state and updates for the starter counter, plus ONNX advisor.

pub mod advisor;
pub mod onnx_policy;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Counter {
    pub value: i64,
    pub quit: bool,
}

#[derive(Debug, Clone, Copy)]
pub enum Action {
    Increment,
    Decrement,
    Reset,
    Quit,
}

impl Counter {
    pub fn update(&mut self, action: Action) {
        match action {
            Action::Increment => self.value = self.value.saturating_add(1),
            Action::Decrement => self.value = self.value.saturating_sub(1),
            Action::Reset => self.value = 0,
            Action::Quit => self.quit = true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_update_state_and_quit() {
        let mut counter = Counter::default();
        counter.update(Action::Increment);
        counter.update(Action::Increment);
        counter.update(Action::Decrement);
        assert_eq!(counter.value, 1);
        counter.update(Action::Reset);
        assert_eq!(counter.value, 0);
        counter.update(Action::Quit);
        assert!(counter.quit);
    }

    #[test]
    fn arithmetic_saturates_at_both_boundaries() {
        let mut counter = Counter {
            value: i64::MAX,
            quit: false,
        };
        counter.update(Action::Increment);
        assert_eq!(counter.value, i64::MAX);
        counter.value = i64::MIN;
        counter.update(Action::Decrement);
        assert_eq!(counter.value, i64::MIN);
    }
}
