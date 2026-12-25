//! Drives the real interface with a scripted mouse and keyboard, without a window or sound card.

use blockhaus::groove;
use blockhaus::model::*;
use blockhaus::ui::{App, Tab};
use eframe::egui::*;

const SIZE: Vec2 = vec2(1440.0, 900.0);

struct Rig {
    ctx: Context,
    app: App,
    t: f64,
    mods: Modifiers,
}

impl Rig {
    fn new(p: Project, tab: Tab) -> Self {
        let ctx = Context::default();
        let mut app = App::new(&ctx, p, false);
        app.tab = tab;
        let mut r = Rig { ctx, app, t: 0.0, mods: Modifiers::NONE };
        r.idle();
        r.idle();
        r
    }
    fn frame(&mut self, mut events: Vec<Event>) {
        events.insert(0, Event::ModifiersChanged(self.mods));
        self.t += 0.05;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            time: Some(self.t),
            focused: true,
            events,
            ..Default::default()
        };
        let app = &mut self.app;
        let _ = self.ctx.run_ui(input, |ui| app.draw(ui));
    }
    fn idle(&mut self) {
        self.frame(vec![]);
    }
    fn button(&self, pos: Pos2, button: PointerButton, pressed: bool) -> Event {
        Event::PointerButton { pos, button, pressed, modifiers: self.mods }
    }
    fn drag_with(&mut self, b: PointerButton, path: &[Pos2]) {
        // Far enough apart in time that separate gestures never read as a double-click.
        self.t += 1.0;
        self.frame(vec![Event::PointerMoved(path[0])]);
        let e = self.button(path[0], b, true);
        self.frame(vec![e]);
        for p in &path[1..] {
            self.frame(vec![Event::PointerMoved(*p)]);
        }
        let e = self.button(*path.last().unwrap(), b, false);
        self.frame(vec![e]);
        self.idle();
    }
    fn click(&mut self, p: Pos2) {
        self.drag_with(PointerButton::Primary, &[p]);
    }
    fn drag(&mut self, path: &[Pos2]) {
        self.drag_with(PointerButton::Primary, path);
    }
    fn right(&mut self, p: Pos2) {
        self.drag_with(PointerButton::Secondary, &[p]);
    }
    fn key(&mut self, key: Key, mods: Modifiers) {
        self.mods = mods;
        self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: mods }]);
        self.frame(vec![Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: mods }]);
        self.mods = Modifiers::NONE;
        self.idle();
    }
}

/// Two drums, a piano, and nothing else.
fn small() -> Project {
    let mut p = Project::default();
    for (i, n) in ["909 kick", "Clap", "Concert grand"].iter().enumerate() {
        p.channels.push(blockhaus::presets::find(n).channel(i as u8));
    }
    p
}

fn step(row: usize, s: usize) -> Pos2 {
    pos2(324.0 + 68.0 * s as f32 + 30.0, 192.0 + 44.0 * row as f32)
}

#[test]
fn steps_paint_erase_and_undo() {
    let mut r = Rig::new(small(), Tab::Beats);
    r.click(step(0, 0));
    assert_eq!(r.app.p.patterns[0].notes.len(), 1);
    assert_eq!(r.app.p.patterns[0].notes[0].ch, 0);
    r.drag(&(0..6).map(|s| step(1, s)).collect::<Vec<_>>());
    assert_eq!(r.app.p.patterns[0].channel(1).count(), 6);
    r.right(step(1, 2));
    assert_eq!(r.app.p.patterns[0].channel(1).count(), 5);
    r.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.p.patterns[0].channel(1).count(), 6, "undo brings the block back");
    r.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.p.patterns[0].channel(1).count(), 0, "a painted stroke is one undo step");
    r.key(Key::Y, Modifiers::COMMAND);
    assert_eq!(r.app.p.patterns[0].channel(1).count(), 6);
    r.mods = Modifiers::SHIFT;
    r.drag(&[step(0, 0), step(0, 0) + vec2(0.0, 12.0)]);
    r.mods = Modifiers::NONE;
    assert!(r.app.p.patterns[0].notes[0].vel < 0.4, "shift+drag sets loudness");
}

#[test]
fn notes_draw_move_resize_and_copy() {
    let mut r = Rig::new(small(), Tab::Notes);
    // Pick the piano in the list, then draw.
    r.click(pos2(98.0, 214.0));
    let at = pos2(300.0, 400.0);
    r.click(at);
    let n = r.app.p.patterns[0].notes.clone();
    assert_eq!(n.len(), 1);
    assert_eq!((n[0].ch, n[0].start, n[0].len), (2, 0, STEP * 2));
    r.drag(&[at, at + vec2(80.0, -17.0), at + vec2(145.0, -34.0)]);
    let m = r.app.p.patterns[0].notes[0];
    assert_eq!(m.pitch, n[0].pitch + 2);
    assert_eq!(m.start, STEP * 2);
    // Its right edge sits at step 4.
    let edge = pos2(262.0 + 4.0 * 72.1 - 3.0, at.y - 34.0);
    r.drag(&[edge, edge + vec2(80.0, 0.0), edge + vec2(144.0, 0.0)]);
    assert_eq!(r.app.p.patterns[0].notes[0].len, STEP * 4);
    r.key(Key::D, Modifiers::COMMAND);
    assert_eq!(r.app.p.patterns[0].notes.len(), 2);
    r.key(Key::ArrowUp, Modifiers::SHIFT);
    assert_eq!(r.app.p.patterns[0].notes[1].pitch, m.pitch + 12, "only the copy is selected");
    r.key(Key::A, Modifiers::COMMAND);
    r.key(Key::Delete, Modifiers::NONE);
    assert!(r.app.p.patterns[0].notes.is_empty());
}

#[test]
fn clips_place_move_stretch_and_remove() {
    let mut r = Rig::new(small(), Tab::Song);
    let bar = |b: f32, t: f32| pos2(162.0 + 56.0 * b, 216.0 + 46.0 * t);
    r.click(bar(1.5, 2.0));
    assert_eq!(r.app.p.clips, [Clip { pattern: 0, track: 2, start: BAR, len: BAR }]);
    r.drag(&[bar(1.5, 2.0), bar(3.0, 1.0), bar(4.5, 0.0)]);
    assert_eq!(r.app.p.clips, [Clip { pattern: 0, track: 0, start: BAR * 4, len: BAR }]);
    r.drag(&[bar(4.95, 0.0), bar(6.0, 0.0), bar(8.0, 0.0)]);
    assert_eq!(r.app.p.clips[0].len, BAR * 4);
    r.right(bar(6.0, 0.0));
    assert!(r.app.p.clips.is_empty());
}

#[test]
fn eraser_removes_bricks_and_notes_until_escape() {
    let mut r = Rig::new(small(), Tab::Song);
    let bar = |b: f32, t: f32| pos2(162.0 + 56.0 * b, 216.0 + 46.0 * t);
    for b in 0..3 {
        r.click(bar(b as f32 + 0.5, 1.0));
    }
    assert_eq!(r.app.p.clips.len(), 3);
    let eraser = pos2(24.0 + 251.0, 143.0);
    r.click(eraser);
    r.click(bar(0.5, 1.0));
    r.click(bar(5.5, 2.0));
    assert_eq!(r.app.p.clips.len(), 2, "the eraser removes and never draws");
    r.key(Key::Escape, Modifiers::NONE);
    r.click(bar(5.5, 2.0));
    assert_eq!(r.app.p.clips.len(), 3);

    r.app.tab = Tab::Notes;
    r.idle();
    r.click(pos2(98.0, 214.0));
    r.click(pos2(300.0, 400.0));
    assert_eq!(r.app.p.patterns[0].notes.len(), 1);
    r.click(pos2(188.0 + 130.0 + 19.0, 143.0));
    r.click(pos2(300.0, 400.0));
    assert!(r.app.p.patterns[0].notes.is_empty());
}

#[test]
fn an_empty_song_offers_to_build_itself() {
    let mut p = small();
    p.patterns[0].toggle_step(0, 0, 60);
    let mut r = Rig::new(p, Tab::Song);
    // The middle of the empty song.
    let song = Rect::from_min_max(pos2(162.0, 194.0), pos2(1416.0, 776.0));
    r.click(song.center() + vec2(0.0, 20.0));
    assert!(r.app.p.song_len() >= BAR * 32, "{:?}", r.app.p.clips);
    r.key(Key::Z, Modifiers::COMMAND);
    assert!(r.app.p.clips.is_empty(), "building is one undo step");
}

#[test]
fn the_start_screen_makes_a_song() {
    let mut r = Rig::new(small(), Tab::Beats);
    r.app.welcome();
    r.idle();
    r.idle();
    // Second tile, "Hip-hop".
    r.click(pos2(620.0, 390.0));
    assert_eq!(r.app.tab, Tab::Song);
    assert!(r.app.p == blockhaus::ideas::starter(1), "got {}", r.app.p.name);
    // Closing it leaves the song alone.
    r.app.welcome();
    r.idle();
    r.key(Key::Escape, Modifiers::NONE);
    r.key(Key::F5, Modifiers::NONE);
    assert_eq!(r.app.tab, Tab::Beats, "shortcuts work again");
    assert!(r.app.p == blockhaus::ideas::starter(1));
}

#[test]
fn double_clicking_a_brick_opens_the_right_editor() {
    let mut r = Rig::new(blockhaus::ideas::starter(0), Tab::Song);
    // Starter tracks run drums, bass, chords, melody.
    for (track, bar, tab) in [(0.0, 5.0, Tab::Beats), (1.0, 9.0, Tab::Notes), (2.0, 2.0, Tab::Notes)] {
        r.app.tab = Tab::Song;
        r.t += 5.0;
        r.idle();
        let at = pos2(162.0 + 56.0 * bar, 216.0 + 46.0 * track);
        r.frame(vec![Event::PointerMoved(at)]);
        for _ in 0..2 {
            let e = [r.button(at, PointerButton::Primary, true), r.button(at, PointerButton::Primary, false)];
            for e in e {
                r.frame(vec![e]);
            }
        }
        r.idle();
        assert_eq!(r.app.tab, tab, "track {track}");
    }
}

#[test]
fn adding_a_sound_plays_it_first() {
    let mut r = Rig::new(small(), Tab::Beats);
    r.click(pos2(82.0, 141.0));
    let row = pos2(700.0, 280.0);
    r.click(row);
    assert_eq!(r.app.p.channels.len(), 3, "one click only plays it");
    r.key(Key::Enter, Modifiers::NONE);
    assert_eq!(r.app.p.channels.len(), 4);
}

#[test]
fn faders_and_towers_move() {
    let mut r = Rig::new(small(), Tab::Mixer);
    let v = r.app.p.channels[0].strip.vol;
    r.drag(&[pos2(62.0, 300.0), pos2(62.0, 350.0), pos2(62.0, 400.0)]);
    assert!(r.app.p.channels[0].strip.vol < v - 0.1);
    r.drag(&[pos2(490.0, 700.0), pos2(490.0, 660.0), pos2(490.0, 620.0)]);
    assert!(r.app.p.channels[0].strip.drive > 0.3, "{:?}", r.app.p.channels[0].strip);
}

#[test]
fn library_swaps_the_instrument_and_keeps_the_part() {
    let mut p = small();
    p.patterns[0].toggle_step(0, 3, 60);
    let mut r = Rig::new(p, Tab::Sound);
    r.click(pos2(420.0, 178.0));
    assert_eq!(r.app.p.channels[0].preset, "808 kick");
    assert_eq!(r.app.p.patterns[0].notes.len(), 1);
}

/// Pokes every corner of every view with a deterministic scatter of gestures. Nothing may panic,
/// and the project has to stay valid.
#[test]
fn survives_random_poking() {
    let threads: Vec<_> = (0..4u32)
        .map(|seed| {
            std::thread::spawn(move || {
                let mut rng = blockhaus::dsp::Rng::new(seed * 7919 + 1);
                let mut r = Rig::new(groove::demo(), Tab::Song);
                let tabs = [Tab::Beats, Tab::Notes, Tab::Song, Tab::Mixer, Tab::Sound];
                for i in 0..3000 {
                    if i % 12 == 0 {
                        r.app.tab = tabs[i / 12 % 5];
                    }
                    let mut u = || rng.uni();
                    // Skip the File and Export menus, which open system dialogs.
                    let mut spot = || pos2(u() * SIZE.x, 64.0 + u() * (SIZE.y - 64.0));
                    let (a, b, c) = (spot(), spot(), spot());
                    let kind = u();
                    if kind < 0.25 {
                        r.right(a);
                    } else if kind < 0.6 {
                        r.click(a);
                    } else if kind < 0.85 {
                        r.drag(&[a, b, c]);
                    } else {
                        let k = [Key::Z, Key::Y, Key::A, Key::D][(u() * 3.99) as usize];
                        r.key(k, Modifiers::COMMAND);
                    }
                    match i % 200 {
                        50 => r.app.welcome(),
                        110 => r.key(Key::F1, Modifiers::NONE),
                        _ => {}
                    }
                    if i % 40 == 39 {
                        r.key(Key::Escape, Modifiers::NONE);
                    }
                }
                let mut fixed = r.app.p.clone();
                fixed.repair();
                assert!(fixed == r.app.p, "the interface left the project in a state that needs repair");
            })
        })
        .collect();
    for t in threads {
        t.join().unwrap();
    }
}

#[test]
fn opening_editing_and_saving_a_song() {
    let file = std::env::temp_dir().join(format!("blockhaus-ui-{}.blockhaus", std::process::id()));
    blockhaus::io::save(&groove::demo(), &file).unwrap();
    let mut r = Rig::new(Project::default(), Tab::Beats);
    r.app.open_file(file.clone());
    r.idle();
    assert!(r.app.p == groove::demo(), "the opened song differs from the saved one");
    r.app.tab = Tab::Beats;
    r.idle();
    // Second step of the kick row.
    r.click(pos2(424.0, 191.0));
    assert!(r.app.p != groove::demo(), "the click should have laid a block");
    r.key(Key::S, Modifiers::COMMAND);
    let back = blockhaus::io::load(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert!(back == r.app.p, "saving lost the edit");
}
