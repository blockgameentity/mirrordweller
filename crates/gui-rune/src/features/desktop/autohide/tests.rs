use super::*;

#[derive(Default)]
struct Fake {
    rect: Option<Rect>,
    pointer: Option<Point>,
    button: Vec<bool>,
    moves: Vec<Point>,
    broken: bool,
}

const SCREEN: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: 1920.0,
    height: 1080.0,
};

impl Fake {
    /// A sidebar against the right edge, the pointer elsewhere.
    fn docked() -> Self {
        Self {
            rect: Some(Rect {
                x: 1540.0,
                y: 100.0,
                width: 380.0,
                height: 800.0,
            }),
            pointer: Some(Point { x: 200.0, y: 200.0 }),
            ..Self::default()
        }
    }
}

impl Desk for Fake {
    fn geometry(&mut self) -> Result<(Rect, Vec<Screen>), String> {
        let screen = Screen {
            id: "one".into(),
            bounds: SCREEN,
            work_area: SCREEN,
            scale: 1.0,
        };
        Ok((self.rect.ok_or("gone")?, vec![screen]))
    }

    fn pointer(&mut self) -> Option<Point> {
        self.pointer
    }

    fn conditions(&mut self, _: bool, _: Instant) -> Result<Conditions, String> {
        Ok(Conditions {
            pointer_down: false,
            blocked: false,
            reveal_allowed: true,
            visible: true,
            minimized: false,
            maximized: false,
        })
    }

    fn place(&mut self, point: Point, _: bool) -> Result<(), String> {
        if self.broken {
            return Err("refused".into());
        }
        self.moves.push(point);
        self.rect = self.rect.map(|rect| rect.at(point));
        Ok(())
    }

    fn taskbar_button(&mut self, shown: bool) -> Result<(), String> {
        self.button.push(shown);
        Ok(())
    }
}

/// Looks every 60 ms for `seconds`.
fn run(control: &mut Control, desk: &mut Fake, from: &mut Instant, seconds: u64, blocked: bool) {
    for _ in 0..seconds * 1000 / 60 {
        *from += Duration::from_millis(60);
        control.step(desk, *from, blocked, true).unwrap();
    }
}

#[test]
fn a_docked_window_tucks_away_and_recovers() {
    let (mut control, mut desk, mut now) = (Control::default(), Fake::docked(), Instant::now());
    run(&mut control, &mut desk, &mut now, 5, false);
    assert!(control.machine.is_hidden(), "moves: {:?}", desk.moves);
    assert_eq!(desk.rect.unwrap().x, SCREEN.width);
    assert_eq!(desk.button.last(), Some(&false));

    control.recover(&mut desk).unwrap();
    assert!(!control.machine.is_hidden());
    assert!(desk.rect.unwrap().x + 380.0 <= SCREEN.width);
    assert_eq!(desk.button.last(), Some(&true));
}

#[test]
fn an_open_dialog_keeps_it_out() {
    let (mut control, mut desk, mut now) = (Control::default(), Fake::docked(), Instant::now());
    run(&mut control, &mut desk, &mut now, 5, true);
    assert!(!control.machine.is_hidden());
}

#[test]
fn nothing_is_looked_at_unless_wanted() {
    let mut control = Control::default();
    assert_eq!(control.interval(false), None);
    assert!(control.interval(true).is_some());
    control.parked = true;
    assert_eq!(control.interval(true), None);
    control.parked = false;
    control.failed = true;
    assert_eq!(control.interval(true), None);
}

#[test]
fn a_refused_move_is_an_error() {
    let (mut control, mut desk, mut now) = (Control::default(), Fake::docked(), Instant::now());
    desk.broken = true;
    let failed = (0..200).any(|_| {
        now += Duration::from_millis(60);
        control.step(&mut desk, now, false, true).is_err()
    });
    assert!(failed);
}
