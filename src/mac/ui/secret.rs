//! A transient overlay. The selected instrument, its preset, and the
//! camera stay in place underneath it.
use super::*;

#[derive(Default)]
pub(super) struct Code {
    matched: usize,
    last: Option<Instant>,
}
impl Code {
    pub fn type_letter(&mut self, letter: u16, now: Instant) -> bool {
        const WORD: &[u8] = b"JUMP";
        if self
            .last
            .is_some_and(|t| now.duration_since(t) > Duration::from_secs(2))
        {
            self.matched = 0;
        }
        self.last = Some(now);
        let key = u8::try_from(letter).unwrap_or(0).to_ascii_uppercase();
        if key == WORD[self.matched] {
            self.matched += 1
        } else {
            self.matched = usize::from(key == WORD[0]);
        }
        if self.matched == WORD.len() {
            *self = Self::default();
            true
        } else {
            false
        }
    }
}

impl State {
    pub(super) fn toggle_jump(&mut self) {
        self.release_input();
        if self.scope.take().is_some() {
            self.panel.controls.jump.store(false, Release);
            if !self.page.playable() {
                self.close();
            }
        } else {
            self.jump_octave = 0;
            self.scope = Some(Default::default());
            self.panel.controls.jump.store(true, Release);
            if self.session.is_none() && self.client.is_some() {
                self.scan();
            }
        }
    }

    pub(super) fn secret_key(&mut self, key: u16, letter: u16) -> bool {
        if self.code.type_letter(letter, Instant::now()) || (self.scope.is_some() && key == 53) {
            self.toggle_jump();
            return true;
        }
        if self.scope.is_some() && letter != 0 && matches!(key, 6 | 7) {
            // Z and X move the typing keyboard between C1 and C7.
            self.jump_octave = (self.jump_octave + if key == 6 { -1 } else { 1 }).clamp(-3, 3);
            return true;
        }
        if self.scope.is_some() && matches!(key, 18..=21) {
            self.toggle_jump();
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_needs_consecutive_letters_and_can_restart_on_j() {
        let now = Instant::now();
        let mut code = Code::default();
        for ch in b"jumxjXumpjjUm" {
            let triggered = code.type_letter(*ch as u16, now);
            assert!(!triggered);
        }
        assert!(code.type_letter('P' as u16, now));
        assert!(!code.type_letter('J' as u16, now));
        for ch in b"UMP" {
            assert!(!code.type_letter(*ch as u16, now + Duration::from_secs(4)));
        }
    }

    #[test]
    fn notes_keep_their_original_pitch_across_octave_changes() {
        let mut state = State::new();
        state.toggle_jump();
        let q = Queue::new();
        state.play_key(40, true, &q);
        assert!(state.secret_key(7, 'x' as u16));
        state.play_key(0, true, &q);
        state.play_key(40, false, &q);
        state.play_key(0, false, &q);
        let mut keys = vec![];
        q.routed(0, &mut Decoder::default(), |owner, e| {
            if let Event::Note(n, v, _) = e {
                keys.push((owner, n, v > 0.))
            }
        });
        assert_eq!(
            keys,
            [
                (13, 72, true),
                (1, 72, true),
                (13, 72, false),
                (1, 72, false)
            ]
        );
    }

    #[test]
    fn enter_play_and_escape_without_changing_the_selected_instrument() {
        for page in [
            Page::Rhodes,
            Page::Grand,
            Page::Organ,
            Page::Local,
            Page::Library,
        ] {
            let mut s = State::new();
            s.page = page;
            s.input = Input::Midi;
            s.settings = true;
            for c in b"jum" {
                assert!(!s.secret_key(0, *c as u16));
            }
            assert!(s.secret_key(35, 'p' as u16));
            assert!(s.scope.is_some() && !s.settings && s.panel.controls.jump.load(Acquire));
            let q = Queue::new();
            assert!(s.play_key(0, true, &q));
            let mut got = false;
            q.routed(0, &mut Decoder::default(), |ch, e| {
                assert!(matches!(e,Event::Note(60,v,_) if v>0.));
                assert_eq!(ch, 1);
                got = true
            });
            assert!(got);
            s.play_key(0, false, &q);
            s.status = "Keyboard Active".into();
            assert!(s.secret_key(53, 0));
            assert_eq!(s.page, page);
            assert!(s.scope.is_none() && !s.panel.controls.jump.load(Acquire));
            if !page.playable() {
                assert!(s.session.is_none() && s.status != "Keyboard Active");
            }
        }
    }
}
