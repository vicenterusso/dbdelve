//! The parameter prompt: values for the `:name` and `${name}` placeholders of
//! what Run is about to send, asked for before anything goes out.
//!
//! The buffer is never touched. The values go into a copy of each statement
//! as it is sent (`sql::with_parameters`), the prompt shows that copy whole
//! before it runs, and Run sends it down the same path as any other Run, so
//! the mode gate reads what the values made of it.

use gpui_component::ActiveTheme;

use super::*;
use crate::ui::code_lines;

/// The prompt over one tab's Run.
pub(crate) struct ParameterPrompt {
    profile: String,
    tab: Tab,
    /// What Run would send, as typed: the selection, or the statement under
    /// the cursor.
    sql: String,
    /// A field per distinct name, in the order the names first appear.
    pub(super) fields: Vec<(String, Entity<InputState>)>,
}

impl ParameterPrompt {
    fn values(&self, cx: &App) -> Vec<(String, String)> {
        self.fields
            .iter()
            .map(|(name, input)| (name.clone(), input.read(cx).value().to_string()))
            .collect()
    }
}

impl Workspace {
    /// Put the prompt up if what Run would send holds a parameter, and say
    /// whether it did.
    pub(super) fn ask_for_parameters(
        &mut self,
        tab: Tab,
        editor: &Entity<EditorState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let (text, selection) = {
            let editor = editor.read(cx);
            (editor.value().to_string(), editor.selected_range())
        };
        let sql = match selection.is_empty() {
            false => text[selection].to_string(),
            true => match self.sql_to_run(editor, cx) {
                Some(Ok((_, sql))) => sql,
                _ => return false,
            },
        };
        let names = sql::parameter_names(self.engine(), &sql);
        let Some(profile) = self.profile().map(|profile| profile.id.clone()) else {
            return false;
        };
        if names.is_empty() {
            return false;
        }
        let mut fields = Vec::new();
        for name in names {
            let value = self.parameter_values.get(&name);
            let value = value.cloned().unwrap_or_default();
            let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
            // Enter in any field is Run, as a form's default button is; the
            // preview follows every keystroke.
            cx.subscribe_in(
                &input,
                window,
                |workspace, _, event: &InputEvent, window, cx| match event {
                    InputEvent::PressEnter { .. } => workspace.run_with_parameters(window, cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                },
            )
            .detach();
            fields.push((name, input));
        }
        let first = fields[0].1.clone();
        self.parameter_prompt = Some(ParameterPrompt {
            profile,
            tab,
            sql,
            fields,
        });
        // The dialog layer takes the keyboard on the frame that raises the
        // prompt; the first field takes it back on the frame after.
        cx.on_next_frame(window, move |_, window, cx| {
            cx.on_next_frame(window, move |workspace, window, cx| {
                if workspace.parameter_prompt.is_some() {
                    first.update(cx, |input, cx| input.focus(window, cx));
                }
            });
        });
        cx.notify();
        true
    }

    /// Run what the prompt shows: the values are remembered for the next
    /// prompt, and the Run that asked goes ahead with them.
    pub(crate) fn run_with_parameters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = self.parameter_prompt.take() else {
            return;
        };
        let values = prompt.values(cx);
        for (name, value) in &values {
            self.parameter_values.insert(name.clone(), value.clone());
        }
        self.refocus_front();
        let front = self
            .profile()
            .map(|profile| (profile.id.clone(), profile.session.active));
        if front == Some((prompt.profile, prompt.tab)) {
            self.parameters_given = Some(values);
            self.run_query(&RunQuery, window, cx);
        }
        cx.notify();
    }

    /// Put the prompt away, nothing run, and hand the keyboard back.
    pub(crate) fn close_parameter_prompt(&mut self, cx: &mut Context<Self>) -> bool {
        // Drawn only over its own connection, so only there does `escape`
        // reach it.
        let Some(prompt) = &self.parameter_prompt else {
            return false;
        };
        if self.profile().map(|profile| &profile.id) != Some(&prompt.profile) {
            return false;
        }
        self.parameter_prompt = None;
        self.refocus_front();
        cx.notify();
        true
    }

    pub(crate) fn render_parameter_prompt(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let prompt = self.parameter_prompt.as_ref()?;
        let profile = self.profile()?;
        if profile.id != prompt.profile || profile.session.active != prompt.tab {
            return None;
        }
        let t = popup_theme(cx);
        let code = fonts(cx).editor.clone();
        let engine = profile.config.engine();
        let sent = sql::with_parameters(engine, &prompt.sql, &prompt.values(cx));
        let lines = code_lines(&sent, engine.syntax(), &cx.theme().highlight_theme);
        let field = |(name, input): &(String, Entity<InputState>)| {
            div()
                .flex()
                .flex_col()
                .gap(px(layout::SPACE_XS))
                .child(
                    div()
                        .font_family(code.clone())
                        .text_size(px(layout::chrome(layout::TEXT_SM)))
                        .text_color(t.text_muted)
                        .child(name.clone()),
                )
                .child(Input::new(input).text_size(px(layout::chrome(layout::TEXT_MD))))
        };
        let cancel_workspace = cx.entity().downgrade();
        let run_workspace = cancel_workspace.clone();
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    dialog(t)
                        .debug_selector(|| "parameters".into())
                        .child(section_label(t, "Parameters"))
                        .child(
                            div()
                                .id("parameters-fields")
                                .max_h(px(layout::DIALOG_TEXT_MAX_HEIGHT))
                                .overflow_y_scroll()
                                .flex()
                                .flex_col()
                                .gap(px(layout::SPACE_SM))
                                .children(prompt.fields.iter().map(field)),
                        )
                        .child(
                            div()
                                .text_size(px(layout::chrome(layout::TEXT_XS)))
                                .text_color(t.text_faint)
                                .child(
                                    "Each value goes in exactly as typed, so quote a string \
                                     yourself: 'abc'. One left empty is sent as written.",
                                ),
                        )
                        .child(
                            div()
                                .id("parameters-sql")
                                .max_h(px(layout::DIALOG_TEXT_MAX_HEIGHT))
                                .overflow_y_scroll()
                                .font_family(code.clone())
                                .text_size(px(layout::chrome(layout::TEXT_SM)))
                                .children(lines.into_iter().map(|line| div().child(line))),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap(px(layout::SPACE_SM))
                                .child(
                                    self.choice(
                                        "parameters",
                                        1,
                                        button(
                                            "parameters-cancel",
                                            "Cancel",
                                            Tone::Quiet,
                                            Control::Standard,
                                            t,
                                        )
                                        .on_click(
                                            move |_, _, cx| {
                                                _ = cancel_workspace.update(cx, |workspace, cx| {
                                                    workspace.close_parameter_prompt(cx);
                                                });
                                            },
                                        ),
                                        t,
                                    ),
                                )
                                .child(
                                    self.choice(
                                        "parameters",
                                        0,
                                        button(
                                            "parameters-run",
                                            "Run",
                                            Tone::Primary,
                                            Control::Standard,
                                            t,
                                        )
                                        .on_click(
                                            move |_, window, cx| {
                                                _ = run_workspace.update(cx, |workspace, cx| {
                                                    workspace.run_with_parameters(window, cx);
                                                });
                                            },
                                        ),
                                        t,
                                    ),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
