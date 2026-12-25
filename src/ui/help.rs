//! Plain-language explanations: what every control does, and how to work each view.

use super::*;

/// One sentence on what a control does to the sound.
pub(super) fn tip(name: &str) -> &'static str {
    match name {
        "Wave A" => "The main tone: smooth, hollow, buzzy or bright.",
        "Wave B" => "A second tone mixed in with the first.",
        "B pitch" => "Tunes the second tone up or down against the first.",
        "A / B mix" => "Balance between the two tones.",
        "Unison" => "Stacks copies of the sound for a bigger, wider tone.",
        "Detune" => "Pulls the copies slightly out of tune, for thickness and shimmer.",
        "Env to cutoff" => "How far each note opens the filter as it starts.",
        "Filter attack" => "How slowly the filter opens.",
        "Filter decay" => "How quickly the filter closes again.",
        "Filter sustain" => "How open the filter stays while the key is down.",
        "LFO rate" => "How fast the wobble goes.",
        "LFO to pitch" => "Wobbles the pitch.",
        "LFO to cutoff" => "Wobbles the brightness.",
        "Ratio 1" | "Ratio 2" => "Changes the character: whole steps ring clear, others sound like metal.",
        "Depth 1" | "Depth 2" => "How bright and complex the tone gets.",
        "Decay 1" | "Decay 2" => "How quickly the brightness fades.",
        "Depth sustain" => "How much brightness stays while the key is down.",
        "Velocity depth" => "How much brighter it gets when you play harder.",
        "16'" | "5 1/3'" | "8'" | "4'" | "2 2/3'" | "2'" | "1 3/5'" | "1 1/3'" | "1'" => "One organ pipe length. Long pipes are deep, short ones are high.",
        "Sub" => "Adds weight an octave below.",
        "Noise" => "Adds hiss and air.",
        "Cutoff" => "Lower is darker and softer, higher is brighter.",
        "Resonance" => "Adds a whistling edge where the filter cuts.",
        "Attack" => "How slowly the sound fades in.",
        "Decay" => "How quickly it dies down after the hit.",
        "Sustain" => "How strongly it holds while the key is down.",
        "Release" => "How long it rings after you let go.",
        "Glide" => "Slides from one note to the next.",
        "Drive" => "Adds grit and loudness.",
        "Voices" => "Play chords, or one note at a time.",
        "Width" => "How far it spreads between left and right.",
        "Feedback" => "Makes the tone rougher and buzzier.",
        "Spread" => "How far the players sit apart, left to right.",
        "Brightness" => "From dark and mellow to bright and clear.",
        "Hammer" => "Soft felt or a hard, clicky strike.",
        "Soundboard" => "The wooden body ringing along.",
        "Damper" | "Key noise" | "Key click" | "Strike noise" | "Attack noise" => "The small mechanical noises of a real instrument.",
        "Tine" => "How bell-like the note is.",
        "Bark" => "The growl when you play hard.",
        "Tone" => "From dark to bright.",
        "Pickup offset" => "Shifts the pickup, from round to hollow.",
        "Tremolo" | "Motor" => "Makes the volume wobble.",
        "Trem rate" | "Motor rate" | "Vibrato rate" => "How fast it wobbles.",
        "Percussion" => "A short click at the start of each note.",
        "Rotor speed" => "How fast the organ speaker spins.",
        "Overdrive" | "Amp drive" => "Pushes the amplifier into distortion.",
        "Body" => "Which instrument the strings are on.",
        "Pick position" => "Near the bridge is thin and sharp, near the neck is round.",
        "Second string" => "Adds a matching string beside each one, as on a twelve-string.",
        "String tune" => "Tunes that second string.",
        "Palm mute" => "Shortens the strings for a chugging sound.",
        "Cabinet" => "The speaker box the amplifier plays through.",
        "Bar" => "What the bars are made of.",
        "Mallet" => "Soft yarn or hard plastic.",
        "Ring" => "How long each note rings.",
        "Section" => "Which players are in the group.",
        "Vibrato" => "Makes the pitch waver, as singers and violinists do.",
        "Breath and bow" => "The air or bow hair you hear up close.",
        "Vowel" => "The shape of the singers' mouths.",
        "Players" => "How many people are playing.",
        "Drum" => "Which drum this is.",
        "Style" => "Where the drum comes from: a studio or a drum machine.",
        "Kit" => "Which set of drums to play.",
        "Tune" => "Raises or lowers the pitch of the drum.",
        "Snap" => "How sharp the hit is.",
        "Root key" => "The key that plays the recording at its own speed.",
        "Fine tune" => "Small tuning corrections.",
        "Start" => "Where in the recording to begin.",
        "End" => "Where in the recording to stop.",
        "Play" => "Play once, or keep repeating.",
        "Direction" => "Forwards or backwards.",
        "Low" => "More or less bass.",
        "Mid" => "More or less body.",
        "High" => "More or less sparkle.",
        "Filter" => "Down removes the highs, up removes the lows.",
        "Squash" => "Evens out loud and quiet, for more punch.",
        "Chorus" => "Doubles the sound with a gentle wobble.",
        "Echo" => "Repeats the sound. Set the timing in the Mixer.",
        "Room" => "Puts the sound in a space. Set its size in the Mixer.",
        "Pump" => "Ducks the sound on every beat, as in dance music.",
        "Room size" => "From a small room to a cathedral.",
        "Softness" => "How dull the walls of the room are.",
        "Echo time" => "How long between repeats, in time with the song.",
        "Echo repeats" => "How many times the echo comes back.",
        "Glue" => "Holds the whole song together and makes it louder.",
        _ => "",
    }
}

const KEYS: [(&str, &str); 9] = [
    ("Space", "Play or pause"),
    ("Home", "Back to the start"),
    ("Ctrl+Z, Ctrl+Y", "Undo, redo"),
    ("Ctrl+S", "Save"),
    ("Ctrl+R", "Record what you play"),
    ("Ctrl+M", "Metronome"),
    ("F5 to F9", "Switch views"),
    ("Letter keys", "Play notes"),
    ("PgUp, PgDn", "Higher or lower octave"),
];

fn gestures(t: Tab) -> &'static [(&'static str, &'static str)] {
    match t {
        Tab::Beats => &[
            ("Click a square", "Lay a block, or take it away"),
            ("Drag along a row", "Lay many at once"),
            ("Shift+drag up or down", "Louder or softer"),
            ("Drop in a beat", "Start from a ready-made groove"),
            ("Click a sound's name", "Hear it and select it"),
            ("Right-click its name", "Rename, copy, fill or delete"),
        ],
        Tab::Notes => &[
            ("Click", "Draw a note"),
            ("Drag a note", "Move it"),
            ("Drag its right edge", "Make it longer or shorter"),
            ("Right-click, or eraser", "Remove notes"),
            ("Ctrl+drag", "Select several"),
            ("Drop in notes", "Ready-made chords, bass and tunes"),
        ],
        Tab::Song => &[
            ("Click a lane", "Place the pattern picked at the top"),
            ("Drag a brick", "Move it. Hold Shift to copy it"),
            ("Drag its right edge", "Repeat it"),
            ("Double-click a brick", "Edit what's inside"),
            ("Right-click, or eraser", "Remove bricks"),
            ("Drag along the bar numbers", "Loop that part"),
        ],
        Tab::Mixer => &[
            ("Drag a fader", "Set how loud a sound is"),
            ("Drag the small block on top", "Move it left or right"),
            ("M and S", "Silence it, or hear only this"),
            ("Click a name", "Show its effects below"),
            ("Drag a tower", "Change an effect"),
            ("Double-click anything", "Put it back"),
        ],
        Tab::Sound => &[
            ("Click a sound in the list", "Use it for this part"),
            ("The small triangle", "Hear it first"),
            ("Drag a tower", "Shape the sound"),
            ("Rest the mouse on a tower", "See what it does"),
            ("More controls", "Show everything there is"),
            ("Double-click a tower", "Put it back"),
        ],
    }
}

impl App {
    pub(super) fn help_modal(&mut self, ctx: &Context) {
        let name = TABS.iter().find(|t| t.0 == self.tab).map_or("", |t| t.1);
        let m = modal(ctx, "help").show(ctx, |ui| {
            let size = vec2(780.0, 392.0);
            ui.set_width(size.x);
            let (mut r, _) = ui.allocate_exact_size(size, Sense::hover());
            let mut head = cut_top(&mut r, 40.0);
            let close = button(ui, "close", cut_right(&mut head, 84.0).shrink2(vec2(0.0, 3.0)), "Close", CONCRETE, false).clicked();
            let left = cut_left(&mut head, 460.0);
            label(ui.painter(), left, &format!("Working in {name}"), 19.0, INK, Align2::LEFT_CENTER);
            cut_top(&mut r, 8.0);
            let list = |ui: &Ui, mut r: Rect, w: f32, rows: &[(&str, &str)]| {
                fill(ui.painter(), r, CONCRETE);
                r = r.shrink2(vec2(14.0, 8.0));
                let h = r.height() / rows.len() as f32;
                for (what, does) in rows {
                    let mut a = cut_top(&mut r, h);
                    label(ui.painter(), cut_left(&mut a, w), what, 14.5, INK, Align2::LEFT_CENTER);
                    label(ui.painter(), a, does, 13.5, INK_SOFT, Align2::LEFT_CENTER);
                }
            };
            let a = cut_left(&mut r, 446.0);
            cut_left(&mut r, 10.0);
            list(ui, a, 196.0, gestures(self.tab));
            list(ui, r, 122.0, &KEYS);
            close
        });
        if m.inner || m.should_close() {
            self.helping = false;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_control_is_explained() {
        let engines = crate::presets::PRESETS.iter().flat_map(|p| p.engine.params());
        let mut bare: Vec<&str> = engines.chain(crate::ui::mixer::EFFECTS.iter().map(|e| &e.0)).map(|d| d.name).filter(|n| super::tip(n).is_empty()).collect();
        bare.sort_unstable();
        bare.dedup();
        assert!(bare.is_empty(), "no explanation for {bare:?}");
    }
}
