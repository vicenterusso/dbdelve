//! Find in Results: a field over the grid in front that washes every cell
//! whose text holds what is typed, and steps the ring through them.
//!
//! ponytail: it reads the rows already in memory and runs no statement, so a
//! row past the row limit or the page is never found. The filter bar is the
//! way to search the server; a find over the whole relation would be a
//! generated `SELECT`, and that is the filter bar's.

use super::*;
use crate::actions::{FindInResults, GridFindNext, GridFindPrevious};
use crate::views::GridFind;

impl Workspace {
    /// Opens the find field over the grid in front, or takes the keyboard
    /// back to it.
    pub(crate) fn find_in_results(
        &mut self,
        _: &FindInResults,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(grid) = self
            .profile()
            .and_then(|profile| profile.session.active_results().cloned())
        else {
            return;
        };
        let input = match &self.grid_find {
            Some(find) if find.grid == grid => find.input.clone(),
            // Open over another grid: it moves to this one.
            _ => {
                self.close_grid_find(cx);
                let input =
                    cx.new(|cx| InputState::new(window, cx).placeholder("Find in results…"));
                let changes = cx.subscribe_in(&input, window, Self::grid_find_event);
                self.grid_find = Some(GridFind {
                    grid,
                    input: input.clone(),
                    drawn: Default::default(),
                    _changes: changes,
                });
                input
            }
        };
        input.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Matches what was typed and sends the ring to the first match from
    /// where it stands, as a browser's find does.
    fn grid_find_event(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (InputEvent::Change, Some(find)) = (event, &self.grid_find) else {
            return;
        };
        let text = input.read(cx).value().to_string();
        find.grid.update(cx, |table, cx| {
            table.delegate_mut().find(&text);
            result_grid::step_found(table, true, true, cx);
        });
        cx.notify();
    }

    pub(crate) fn grid_find_next(
        &mut self,
        _: &GridFindNext,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_grid_find(true, cx);
    }

    pub(crate) fn grid_find_previous(
        &mut self,
        _: &GridFindPrevious,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_grid_find(false, cx);
    }

    fn step_grid_find(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(find) = &self.grid_find {
            find.grid.update(cx, |table, cx| {
                result_grid::step_found(table, forward, false, cx)
            });
        }
    }

    /// `escape` from the find field, or from its grid: the field and its
    /// washes go, and the keyboard lands on the grid, the ring on the last
    /// match. False when neither had the keyboard, for `escape` to go on.
    pub(crate) fn escape_grid_find(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(find) = &self.grid_find else {
            return false;
        };
        if !find.input.focus_handle(cx).is_focused(window)
            && !find.grid.focus_handle(cx).is_focused(window)
        {
            return false;
        }
        let grid = find.grid.clone();
        self.close_grid_find(cx);
        grid.update(cx, |table, cx| {
            result_grid::take_keyboard(table, window, cx)
        });
        cx.notify();
        true
    }

    /// Puts the find field away and the matches its grid paints.
    pub(crate) fn close_grid_find(&mut self, cx: &mut Context<Self>) {
        if let Some(find) = self.grid_find.take() {
            find.grid.update(cx, |table, cx| {
                table.delegate_mut().find("");
                cx.notify();
            });
        }
    }

    /// A field its grid no longer draws -- another tab in front, the rows
    /// folded away or given over to a message -- is put away, and the
    /// keyboard it held goes to the surface in front. Run after the frame that
    /// found it undrawn, which holds the workspace while it is drawn.
    pub(crate) fn drop_undrawn_grid_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(find) = &self.grid_find else {
            return;
        };
        if find.drawn.get() {
            return;
        }
        let focused = find.input.focus_handle(cx).is_focused(window);
        self.close_grid_find(cx);
        if focused {
            self.refocus_front();
        }
        cx.notify();
    }
}
