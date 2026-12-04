//! Light motion for the surfaces Folio draws itself.
//!
//! The framework's widgets already move on its motion service (hover, menus and dialogs fade
//! and rise on `craft::ui::runtime::motion`'s tokens), but the surfaces owned here — the File
//! page, the ribbon, the canvas, the Quick Dock — swap their contents within a single pass, so
//! switching a ribbon tab, opening a document or asking for the File page read as jump cuts.
//! The helpers in this module give those swaps a short fade, and nothing more: 150 ms easing
//! out, with no travel, so nothing the user is aiming at ever moves while it fades.
//!
//! Everything follows the Animation setting (Options ▸ Display ▸ Animation, resolved against
//! the operating system's reduced-motion preference by [`WordApp::animations_on`]). With
//! animation off the helpers answer fully opaque and never ask for another pass, and with it
//! reduced the framework's motion table still runs fades — it only drops travel — so these
//! fades run too. A fade asks for repaints only while it is running, so an idle window still
//! sleeps.

use egui::{Id, Ui};

use crate::WordApp;

/// How long a fade runs, in seconds: long enough to register, short enough to never make a
/// switch feel like it is loading.
const FADE_SECONDS: f64 = 0.15;

/// One fade's memory: which showing it belongs to and when that showing began (pass time, the
/// clock egui's `InputState` keeps). Stored in the context's temporary data under the scope's
/// id, so a fade is per window and is forgotten with it.
#[derive(Clone, Default)]
struct Fade {
    showing: String,
    started: f64,
}

/// The eased end of a fade: fast at first, settling into opaque.
fn ease_out(progress: f32) -> f32 {
    let rest = 1.0 - progress.clamp(0.0, 1.0);
    1.0 - rest * rest * rest
}

/// The opacity to paint `scope`'s surface with while it shows `showing`: the fade restarts
/// whenever `showing` changes, climbing from `floor` to fully opaque over [`FADE_SECONDS`].
///
/// `floor` is 0 for a surface that appears (the File page opening, a document arriving, the
/// Quick Dock popping in) and higher for one that only swaps its contents (a ribbon tab, an
/// Options pane), where starting from nothing would blink the frame the swap keeps. Call it
/// once per pass for every pass of the surface's life — including, for a surface that can be
/// hidden, the passes where it is hidden: pass a distinct `showing` for the hidden state (or
/// call [`hidden`]) so the next appearance starts a fresh fade.
pub(crate) fn fade(ui: &Ui, app: &WordApp, scope: &str, showing: &str, floor: f32) -> f32 {
    let ctx = ui.ctx();
    let id = Id::unique(("folio.motion", scope));
    let now = ctx.input(|i| i.time);
    if !app.animations_on() {
        // Stay current while animation is off, so switching it back on replays no stale fade.
        ctx.data_mut(|data| data.insert_temp(id, Fade { showing: showing.to_string(), started: now }));
        return 1.0;
    }
    let mut fade = ctx.data_mut(|data| data.get_temp::<Fade>(id).unwrap_or_default());
    if fade.showing != showing {
        fade.showing = showing.to_string();
        fade.started = now;
        ctx.data_mut(|data| data.insert_temp(id, fade.clone()));
    }
    let progress = ((now - fade.started) / FADE_SECONDS).clamp(0.0, 1.0) as f32;
    if progress < 1.0 {
        // The fade is the only reason to repaint, and a frame ahead is soon enough: an
        // immediate request would read as "never settles" to anything watching the pass.
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
    floor + (1.0 - floor) * ease_out(progress)
}

/// Marks `scope`'s surface hidden for this pass, so its next appearance fades in again. For
/// surfaces whose draw function returns early while they are away (the Quick Dock): call this
/// on the way out.
pub(crate) fn hidden(ui: &Ui, scope: &str) {
    let ctx = ui.ctx();
    let id = Id::unique(("folio.motion", scope));
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|data| data.insert_temp(id, Fade { showing: String::new(), started: now }));
}

#[cfg(test)]
mod tests {
    use super::ease_out;

    #[test]
    fn ease_out_starts_fast_and_lands_exactly() {
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        // Most of the way early, then settling: a quarter through is already over half opaque.
        assert!(ease_out(0.25) > 0.5);
        // Out-of-range progress is clamped, never over- or under-shooting.
        assert_eq!(ease_out(-0.5), 0.0);
        assert_eq!(ease_out(1.5), 1.0);
    }

    #[test]
    fn ease_out_never_goes_backwards() {
        let mut last = ease_out(0.0);
        for step in 1..=20 {
            let next = ease_out(step as f32 / 20.0);
            assert!(next >= last, "ease_out decreased at step {step}");
            last = next;
        }
    }
}
