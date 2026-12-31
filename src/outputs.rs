//! The window in which the user chooses the device of a strip or bus, grouped as in Voicemeeter. For A1 and
//! Hardware In 1-5 it also has the ASIO patch, and for strips the programs that play into them. Without a strip or bus it
//! puts things on the Audio Flow page: programs and input devices, or output devices.

use crate::flow::{self, Id};
use crate::mixer::{ASIO_INPUTS, Connection, DEVICE_BUSES, Line, Mixer};
use crate::programs::{self, Programs, Running};
use crate::remote::{Kind, Output};
use crate::settings::{Application, Settings};
use crate::sources::{Sources, add_program, read_icons};
use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, ElementId, Entity, Image, PathPromptOptions, Role, SharedString, Window, div, img, px,
};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

pub const KINDS: [(Kind, &str); 4] = [(Kind::Asio, "ASIO"), (Kind::Wdm, "WDM"), (Kind::Ks, "KS"), (Kind::Mme, "MME")];

/// What a strip has and a bus has not. For the Audio Flow page: what its first section has and the last one has not.
pub struct Applications {
    sources: Entity<Sources>,
    settings: Entity<Settings>,
    programs: Option<Arc<dyn Programs>>,
    /// The programs with a window, by `programs::key`.
    running: BTreeMap<String, Running>,
    file: Entity<InputState>,
}

impl Applications {
    pub fn new(
        sources: Entity<Sources>,
        settings: Entity<Settings>,
        programs: Option<Arc<dyn Programs>>,
        window: &mut Window,
        cx: &mut Context<Outputs>,
    ) -> Self {
        cx.observe(&sources, |_, _, cx| cx.notify()).detach();
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        let file = cx.new(|cx| InputState::new(window, cx).placeholder("Program name or file, such as game.exe"));
        if let Some(programs) = programs.clone() {
            let running = cx.background_executor().spawn(async move {
                let running = programs.running();
                let files = running.iter().map(|(program, running)| (program.clone(), running.file.clone()));
                let icons = read_icons(&*programs, files.collect());
                (running, icons)
            });
            cx.spawn(async move |this, cx| {
                let (running, icons) = running.await;
                this.update(cx, |this, cx| {
                    let applications = this.applications.as_mut().unwrap();
                    applications.running = running;
                    applications.sources.update(cx, |sources, _| sources.add_icons(icons));
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        Self { sources, settings, programs, running: BTreeMap::new(), file }
    }
}

pub struct Outputs {
    /// `None` for the Audio Flow page.
    line: Option<Line>,
    title: String,
    mixer: Entity<Mixer>,
    settings: Entity<Settings>,
    search: Entity<InputState>,
    /// The titles of the sections that are folded up.
    closed: HashSet<&'static str>,
    applications: Option<Applications>,
    /// Why the last click did not do what the user expects.
    problem: Option<String>,
}

impl Outputs {
    pub fn new(
        line: Option<Line>,
        title: String,
        mixer: Entity<Mixer>,
        settings: Entity<Settings>,
        applications: Option<Applications>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&mixer, |_, _, cx| cx.notify()).detach();
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        Self { line, title, mixer, settings, search, closed: HashSet::new(), applications, problem: None }
    }

    /// One line of the list; `None` stands for no device.
    fn choice(&self, id: ElementId, device: Option<Output>, enabled: bool, cx: &Context<Self>) -> AnyElement {
        let (selected, used) = match (self.line, &device) {
            (Some(line), device) => (self.mixer.read(cx).is_selected(line, device.as_ref()), false),
            (None, Some(device)) => self.on_page(device, cx),
            (None, None) => (false, false),
        };
        let none = if matches!(self.line, Some(Line::Strip(_))) { "No input device" } else { "None" };
        let name = match (&device, device.as_ref().map(|device| self.id(device))) {
            (_, Some(Id::Asio(input))) => format!("ASIO input {input}"),
            (device, _) => device.as_ref().map_or(none.into(), |device| device.name.clone()),
        };
        let mark = Icon::new(IconName::Check).small().when(!selected, |mark| mark.invisible());
        Button::new(id)
            .ghost()
            .small()
            .w_full()
            .justify_start()
            .toggled(selected)
            .disabled(!enabled || used)
            .accessibility_label(if used { format!("{name}, in use") } else { name.clone() })
            .on_click(cx.listener(move |this, _, _, cx| match (this.line, &device) {
                (Some(line), device) => this.mixer.update(cx, |mixer, cx| {
                    mixer.set_device(line, device.clone());
                    cx.notify();
                }),
                (None, Some(device)) => {
                    let id = this.id(device);
                    let saved = this.settings.update(cx, |settings, cx| {
                        cx.notify();
                        if selected { flow::take_off(&id, settings) } else { flow::put_on_page(&id, settings) }
                    });
                    this.problem = saved.err();
                    cx.notify();
                }
                (None, None) => {}
            }))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .h_flex()
                    .gap_2()
                    .child(mark)
                    .child(div().min_w_0().truncate().child(name))
                    .children(used.then(|| div().flex_none().text_xs().child("In use"))),
            )
            .into_any_element()
    }

    /// The item of a device on the Audio Flow page.
    fn id(&self, device: &Output) -> Id {
        let name = device.name.clone();
        match (self.line, &self.applications, device.kind) {
            // Numbered, as in the settings.
            (None, Some(_), Kind::Asio) => Id::Asio(name.parse().unwrap_or_default()),
            (None, Some(_), kind) => Id::Input(name, kind),
            (_, _, kind) => Id::Output(name, kind),
        }
    }

    /// Whether a device is on the Audio Flow page, and whether a strip or bus uses it.
    fn on_page(&self, device: &Output, cx: &App) -> (bool, bool) {
        let id = self.id(device);
        let used = !flow::users(&id, self.mixer.read(cx)).is_empty();
        (used || flow::is_added(&id, self.settings.read(cx)), used)
    }

    /// A title that folds its content up and down.
    fn section(
        &self,
        title: &'static str,
        note: Option<&'static str>,
        dim: bool,
        content: Vec<AnyElement>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let grey = cx.theme().muted_foreground;
        // What was found must be seen.
        let open = !self.closed.contains(title) || !self.search.read(cx).value().is_empty();
        let arrow = if open { IconName::ChevronDown } else { IconName::ChevronRight };
        let heading = Button::new(title)
            .ghost()
            .small()
            .w_full()
            .justify_start()
            .aria_expanded(open)
            .accessibility_label(title)
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.closed.remove(title) {
                    this.closed.insert(title);
                }
                cx.notify();
            }))
            .child(
                div()
                    .w_full()
                    .h_flex()
                    .gap_2()
                    .child(Icon::new(arrow).small())
                    .child(div().font_semibold().when(dim, |this| this.text_color(grey)).child(title))
                    .children(note.map(|note| div().text_xs().text_color(grey).child(note))),
            );
        div().v_flex().child(heading).when(open, |this| this.children(content)).into_any_element()
    }

    /// Which ASIO input each strip hears, or only this one.
    fn patch(&self, enabled: bool, cx: &Context<Self>) -> AnyElement {
        let grey = cx.theme().muted_foreground;
        let strips = match self.line {
            Some(Line::Strip(i)) => i..i + 1,
            _ => 0..DEVICE_BUSES,
        };
        let rows = strips.map(|strip| {
            let name = self.mixer.read(cx).name(Line::Strip(strip));
            let side = |side: usize, word: &str| {
                let channel = 2 * strip + side;
                let input = match self.mixer.read(cx).patch(channel) {
                    0 => "-".to_owned(),
                    input => input.to_string(),
                };
                Button::new(("patch", channel))
                    .outline()
                    .small()
                    .w(px(40.))
                    .disabled(!enabled)
                    .accessibility_label(format!("IN {} {word}, ASIO input {input}", strip + 1))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.mixer.update(cx, |mixer, cx| {
                            mixer.next_patch(channel);
                            cx.notify();
                        });
                    }))
                    .label(input)
            };
            div()
                .h_flex()
                .gap_2()
                .pl(px(32.))
                .pr_2()
                .py_0p5()
                .text_sm()
                .child(div().w(px(36.)).child(format!("IN {}", strip + 1)))
                .child(div().flex_1().min_w_0().truncate().text_color(grey).child(name))
                .child(side(0, "left"))
                .child(side(1, "right"))
                .into_any_element()
        });
        let help = "Left and right channel; click to change. Works for strips without an input device of their own.";
        div()
            .v_flex()
            .pb_2()
            .child(div().pl(px(32.)).pt_1().text_sm().font_semibold().child("ASIO inputs to strips"))
            .child(div().pl(px(32.)).pr_2().text_xs().text_color(grey).child(help))
            .children(rows)
            .into_any_element()
    }

    /// Puts a program under this strip, or on the Audio Flow page.
    fn add(&mut self, program: String, title: String, file: Option<PathBuf>, cx: &mut Context<Self>) {
        let Some(applications) = &self.applications else { return };
        let file = file.or_else(|| applications.running.get(&program).map(|running| running.file.clone()));
        let (sources, settings, names) = (&applications.sources, &applications.settings, (&*program, &*title));
        let added = match self.line {
            Some(Line::Strip(strip)) => add_program(sources, settings, names, file, strip, cx),
            _ => settings.update(cx, |settings, cx| {
                cx.notify();
                flow::put_application_on_page(names, file, settings)
            }),
        };
        self.problem = added.err();
        // Its icon may be a new one.
        if let Some(programs) = &applications.programs {
            programs.changed().store(true, Ordering::Release);
        }
        cx.notify();
    }

    /// Back to the default device of Windows. On the Audio Flow page: only off that page.
    fn remove(&mut self, program: &str, title: &str, cx: &mut Context<Self>) {
        if self.line.is_none() {
            let id = Id::Program(program.into());
            let saved = self.settings.update(cx, |settings, cx| {
                cx.notify();
                flow::take_off(&id, settings)
            });
            self.problem = saved.err();
            return cx.notify();
        }
        let (Some(Line::Strip(strip)), Some(applications)) = (self.line, &mut self.applications) else { return };
        let settings = applications.settings.read(cx);
        if settings.applications.get(program).is_some_and(|saved| saved.also().any(|also| also == strip)) {
            return self.show_also(program, title, false, cx);
        }
        // It would leave the strip where it belongs, and stay here.
        let sources = applications.sources.read(cx);
        if sources.is_open(program) && !sources.is_sent_to(program, strip) {
            self.problem = Some(format!("Change it in the settings of {title}."));
            return cx.notify();
        }
        cx.notify();
        let saved = applications.settings.update(cx, |settings, cx| {
            cx.notify();
            settings.change(|s| drop(s.applications.remove(program)))
        });
        self.problem = saved.err().map(|e| format!("The settings cannot be saved: {e}"));
        if applications.sources.read(cx).is_open(program) {
            if applications.sources.read(cx).is_default(strip) {
                self.problem = Some(format!(
                    "{title} now uses the default device of Windows. That is this strip, so it stays here. \
                     To move it, add it to another strip."
                ));
            }
            let now = cx.background_executor().now();
            applications.sources.update(cx, |sources, cx| {
                sources.route(program, None, now);
                cx.notify();
            });
        }
    }

    /// Shows a program under this strip too, or no more, without moving it.
    fn show_also(&mut self, program: &str, title: &str, show: bool, cx: &mut Context<Self>) {
        let (Some(Line::Strip(strip)), Some(applications)) = (self.line, &mut self.applications) else { return };
        let now = applications.sources.read(cx).strips_of(program, applications.settings.read(cx));
        let new = Application::new(title.into(), now.first().copied().or(Some(strip)), false);
        let saved = applications.settings.update(cx, |settings, cx| {
            cx.notify();
            settings.change(|s| s.applications.entry(program.into()).or_insert(new).show_also(strip, show))
        });
        self.problem = saved.err().map(|e| format!("The settings cannot be saved: {e}"));
        cx.notify();
    }

    /// Adds what is in the text box.
    fn add_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let known = self.programs(cx);
        let Some(applications) = &mut self.applications else { return };
        let text = applications.file.read(cx).value().trim().trim_matches('"').to_owned();
        let file = Path::new(&text);
        let mut program = programs::key(file);
        if program.is_empty() {
            return;
        }
        if file.extension().is_none() {
            program.push_str(".exe");
        }
        let problem = if !program.ends_with(".exe") {
            Some("Choose a program. Its file name ends with .exe.")
        } else if text.contains(['\\', '/']) && !file.is_file() {
            Some("There is no such file.")
        } else {
            None
        };
        if let Some(problem) = problem {
            self.problem = Some(problem.into());
            return cx.notify();
        }
        let title = match (&applications.programs, known.get(&program).cloned()) {
            (_, Some(title)) => title,
            (Some(programs), None) if file.is_file() => programs.title(file),
            _ => file.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
        };
        let file = file.is_file().then(|| file.to_owned());
        self.add(program, title, file, cx);
        if let Some(applications) = &self.applications {
            applications.file.clone().update(cx, |file, cx| file.set_value("", window, cx));
        }
    }

    fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files: true, directories: false, multiple: false, prompt: None };
        let chosen = cx.prompt_for_paths(options);
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(files))) = chosen.await else { return };
            let Some(file) = files.first().map(|file| file.display().to_string()) else { return };
            this.update_in(cx, |this, window, cx| {
                if let Some(applications) = &this.applications {
                    applications.file.clone().update(cx, |input, cx| input.set_value(file, window, cx));
                }
            })
            .ok();
        })
        .detach();
    }

    /// The programs to choose from, with their titles.
    fn programs(&self, cx: &App) -> BTreeMap<String, String> {
        let Some(applications) = &self.applications else { return BTreeMap::new() };
        let running = applications.running.iter();
        let mut programs: BTreeMap<_, _> =
            running.map(|(program, running)| (program.clone(), running.title.clone())).collect();
        let saved = &applications.settings.read(cx).applications;
        programs.extend(saved.iter().map(|(program, saved)| (program.clone(), saved.title.clone())));
        let open = applications.sources.read(cx).programs();
        programs.extend(open.into_iter().map(|(program, title)| (program.to_owned(), title.to_owned())));
        programs
    }

    /// The programs, and a text box for one that is not listed.
    fn programs_section(&self, strip: Option<usize>, search: &str, cx: &Context<Self>) -> Option<AnyElement> {
        let applications = self.applications.as_ref()?;
        let grey = cx.theme().muted_foreground;
        let settings = applications.settings.read(cx);
        let mut programs: Vec<_> = self.programs(cx).into_iter().collect();
        programs.retain(|(program, title)| title.to_lowercase().contains(search) || program.contains(search));
        programs.sort_by_key(|(_, title)| title.to_lowercase());
        if programs.is_empty() && !search.is_empty() {
            return None;
        }
        let mut lines = Vec::new();
        for (program, title) in programs {
            let strips = applications.sources.read(cx).strips_of(&program, settings);
            let here = match strip {
                Some(strip) => strips.contains(&strip),
                None => settings.applications.contains_key(&program),
            };
            let others = strips.iter().filter(|other| strip.is_some_and(|strip| **other != strip)).map(|other| {
                let name = self.mixer.read(cx).name(Line::Strip(*other));
                if name.is_empty() { settings.words.of(Line::Strip(*other)) } else { name }
            });
            let others = others.collect::<Vec<_>>().join(", ");
            let is_open = strip.is_none() && applications.sources.read(cx).is_open(&program);
            let others = if is_open { "On the page while it is open".into() } else { others };
            let id = SharedString::from(format!("application-{program}"));
            let mark = Icon::new(IconName::Check).small().when(!here, |mark| mark.invisible());
            let label = title.clone();
            let icon = program_icon(applications.sources.read(cx).icon(&program), cx);
            let is_connected = |strip| applications.sources.read(cx).is_connected(&program, strip);
            let also = (!here && strip.is_some_and(is_connected)).then(|| {
                let (program, title) = (program.clone(), title.clone());
                Button::new(SharedString::from(format!("also-{program}")))
                    .outline()
                    .xsmall()
                    .label("Show here too")
                    .accessibility_label(format!("Show {title} here too"))
                    .tooltip("It has opened this device as well. This does not move it.")
                    .on_click(cx.listener(move |this, _, _, cx| this.show_also(&program, &title, true, cx)))
            });
            let line = Button::new(id)
                .ghost()
                .small()
                .flex_1()
                .min_w_0()
                .justify_start()
                .toggled(here)
                .accessibility_label(title.clone())
                .tooltip(program.clone())
                .on_click(cx.listener(move |this, _, _, cx| {
                    if here {
                        this.remove(&program, &title, cx);
                    } else {
                        this.add(program.clone(), title.clone(), None, cx);
                    }
                }))
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .h_flex()
                        .gap_2()
                        .child(mark)
                        .child(icon)
                        .child(div().min_w_0().truncate().child(label))
                        .child(div().flex_1().min_w_0().truncate().text_xs().text_color(grey).child(others)),
                );
            lines.push(div().w_full().h_flex().gap_2().child(line).children(also).into_any_element());
        }
        let other = div()
            .v_flex()
            .gap_1()
            .pl(px(32.))
            .pr_2()
            .py_2()
            .child(div().text_sm().font_semibold().child("Another application"))
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(Input::new(&applications.file).id("file").small()))
                    .child(
                        Button::new("browse")
                            .outline()
                            .small()
                            .label("Browse")
                            .on_click(cx.listener(|this, _, window, cx| this.browse(window, cx))),
                    )
                    .child(
                        Button::new("add-file")
                            .primary()
                            .small()
                            .label("Add")
                            .on_click(cx.listener(|this, _, window, cx| this.add_file(window, cx))),
                    ),
            )
            .child(div().text_xs().text_color(grey).child(if strip.is_some() {
                "It moves to this strip when it plays for the first time."
            } else {
                "It is put on the Audio Flow page. Drag it to a strip there."
            }));
        lines.push(other.into_any_element());
        Some(self.section("Applications", None, false, lines, cx))
    }
}

/// A program's own icon, or a common one.
pub fn program_icon(icon: Option<Arc<Image>>, cx: &App) -> AnyElement {
    match icon {
        Some(icon) => img(icon).flex_none().size(px(18.)).into_any_element(),
        None => {
            let icon = Icon::new(IconName::AppWindow).small().text_color(cx.theme().muted_foreground);
            div().flex_none().w(px(18.)).flex().justify_center().child(icon).into_any_element()
        }
    }
}

impl Render for Outputs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let grey = cx.theme().muted_foreground;
        let mixer = self.mixer.read(cx);
        let connected = mixer.connection() == Connection::Connected;
        let search = self.search.read(cx).value().trim().to_lowercase();
        let mut sections = Vec::new();
        let mut found = false;
        // For the Audio Flow page: strip 1 can use every input device, and A1 every output device.
        let line = self.line.unwrap_or(if self.applications.is_some() { Line::Strip(0) } else { Line::Bus(0) });
        if let Line::Strip(strip) = line {
            sections.extend(self.programs_section(self.line.map(|_| strip), &search, cx));
            found = !sections.is_empty();
        }
        let has_device = line.vaio() < DEVICE_BUSES;
        let kinds =
            KINDS.into_iter().filter(|(kind, _)| has_device && (*kind != Kind::Asio || matches!(line, Line::Bus(_))));
        if matches!(self.line, Some(Line::Strip(_))) && has_device {
            sections.push(self.choice("no-device".into(), None, connected, cx));
            if self.mixer.read(cx).uses_asio() {
                sections.push(self.patch(connected, cx));
            }
        }
        if self.line.is_none() && self.applications.is_some() && self.mixer.read(cx).uses_asio() {
            let inputs = (1..=ASIO_INPUTS).filter(|input| format!("asio input {input}").contains(&search));
            let input = |input: usize| Output { name: input.to_string(), kind: Kind::Asio };
            let lines: Vec<_> =
                inputs.map(|i| self.choice(("ASIO", i).into(), Some(input(i)), connected, cx)).collect();
            if !lines.is_empty() {
                found = true;
                sections.push(self.section("ASIO inputs", None, false, lines, cx));
            }
        }
        // For the Audio Flow page: the devices, and whether one of them is not on it yet.
        let (mut some, mut left) = (false, false);
        for (kind, title) in kinds {
            let allowed = Mixer::allows(line, kind);
            let mut devices = self.mixer.read(cx).choices(line, kind);
            some |= !devices.is_empty();
            left |= devices.iter().any(|device| !self.on_page(device, cx).0);
            devices.retain(|device| device.name.to_lowercase().contains(&search));
            found |= !devices.is_empty();
            if devices.is_empty() && !search.is_empty() {
                continue;
            }
            let note = match (allowed, devices.is_empty()) {
                (false, _) => Some("Only A1 can use ASIO."),
                (true, true) => Some("No devices found."),
                (true, false) => None,
            };
            let enabled = connected && allowed;
            let mut lines = Vec::new();
            for (i, device) in devices.into_iter().enumerate() {
                let patched = allowed
                    && kind == Kind::Asio
                    && self.line.is_some_and(|line| self.mixer.read(cx).is_selected(line, Some(&device)));
                lines.push(self.choice((title, i).into(), Some(device), enabled, cx));
                if patched {
                    lines.push(self.patch(connected, cx));
                }
            }
            sections.push(self.section(title, note, !allowed, lines, cx));
        }
        let nothing = (!found && !search.is_empty()).then(|| {
            let text = "Nothing has this in its name.";
            div().id("nothing").role(Role::Status).aria_label(text).test_support().px_2().text_color(grey).child(text)
        });
        // They hear it through the device of A1.
        let strips = if self.line == Some(Line::Bus(0)) { self.mixer.read(cx).asio_strips() } else { None };
        let warning = strips.map(|strips| {
            let text =
                SharedString::from(format!("Another kind of device than ASIO takes the ASIO inputs from {strips}."));
            let warning = div().id("asio-strips").role(Role::Status).aria_label(text.clone()).test_support();
            warning.px_2().text_sm().text_color(cx.theme().warning).child(text)
        });
        let complete = (self.line.is_none() && self.applications.is_none() && some && !left).then(|| {
            let text = "Every output device is on the page. There is nothing left to add.";
            let notice = div().id("complete").role(Role::Status).aria_label(text).test_support();
            notice.px_2().text_sm().text_color(grey).child(text)
        });
        let problem = self.problem.clone().map(|text| {
            let text = SharedString::from(text);
            let notice = div().id("problem").role(Role::Status).aria_label(text.clone()).test_support();
            notice.px_2().text_sm().text_color(cx.theme().warning).child(text)
        });
        div()
            .v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(TitleBar::new().child(self.title.clone()))
            .child(div().flex_none().px_4().pt_4().child(
                Input::new(&self.search).id("search").cleanable(true).prefix(Icon::new(IconName::Search).small()),
            ))
            .child(
                div()
                    .id("devices")
                    .role(Role::Group)
                    .aria_label(if matches!(line, Line::Strip(_)) {
                        "Applications and devices"
                    } else {
                        "Output devices"
                    })
                    .test_support()
                    .v_flex()
                    .flex_1()
                    .min_h_0()
                    .p_4()
                    .gap_3()
                    .overflow_y_scroll()
                    .children((!connected).then_some("Voicemeeter is not running."))
                    .children(problem)
                    .children(complete)
                    .children(warning)
                    .when(matches!(self.line, Some(Line::Bus(_))), |this| {
                        this.child(self.choice("no-device".into(), None, connected, cx))
                    })
                    .children(sections)
                    .children(nothing),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{advance, open, press_on};
    use crate::remote::fake::Fake;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AnyWindowHandle, TestAppContext};
    use std::sync::Arc;

    fn act<R>(cx: &mut TestAppContext, window: AnyWindowHandle, action: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let result = cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            action(window, cx)
        });
        cx.run_until_parked();
        result.unwrap()
    }

    fn right_click(
        cx: &mut TestAppContext,
        main: AnyWindowHandle,
        id: impl Into<ElementId>,
    ) -> Option<AnyWindowHandle> {
        let before = cx.windows();
        act(cx, main, |w, cx| w.right_click(id, cx));
        advance(cx, 100);
        cx.windows().into_iter().find(|window| !before.contains(window))
    }

    #[gpui_kit::test]
    fn a_right_click_on_the_device_offers_what_the_bus_can_use(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        let device = |kind, name: &str| Output { name: name.into(), kind };
        fake.state().outputs = vec![
            device(Kind::Wdm, "Speakers"),
            device(Kind::Ks, "Speakers"),
            device(Kind::Mme, "Speakers"),
            device(Kind::Asio, "Interface"),
        ];
        let main = open(cx, fake.clone(), 1900., 1000.);
        advance(cx, 300);
        let run = |cx: &mut TestAppContext| {
            for _ in 0..5 {
                fake.tick(20);
                advance(cx, 20);
            }
        };
        for (bus, name) in ["A1", "A2", "A5"].into_iter().zip([0usize, 1, 4]).map(|(name, bus)| (bus, name)) {
            let window = right_click(cx, main, ("device", bus)).expect(name);
            for (section, parameter) in [("WDM", "wdm"), ("KS", "ks"), ("MME", "mme"), ("ASIO", "asio")] {
                act(cx, window, |w, cx| w.click((section, 0usize), cx));
                run(cx);
                let shown = act(cx, main, |w, _| w.find(("device", bus)).label().unwrap().to_owned());
                if (section, bus > 0) == ("ASIO", true) {
                    assert_eq!(fake.take_writes(), [""; 0], "{name}");
                    assert!(shown.ends_with("Speakers"), "{shown}");
                } else {
                    let device = if section == "ASIO" { "Interface" } else { "Speakers" };
                    assert_eq!(fake.take_writes(), [format!("Bus[{bus}].device.{parameter}={device}")]);
                    assert!(shown.ends_with(device), "{shown}");
                }
            }
            act(cx, window, |w, cx| w.click("no-device", cx));
            run(cx);
            assert_eq!(fake.take_writes(), [format!("Bus[{bus}].device.wdm=")]);
        }
    }

    fn window_of_a1(cx: &mut TestAppContext, fake: &Arc<Fake>) -> AnyWindowHandle {
        let device = |kind, name: &str| Output { name: name.into(), kind };
        fake.state().outputs = vec![
            device(Kind::Wdm, "Speakers"),
            device(Kind::Wdm, "Headphones"),
            device(Kind::Ks, "Speakers"),
            device(Kind::Asio, "Interface"),
        ];
        let main = open(cx, fake.clone(), 1900., 1000.);
        advance(cx, 300);
        right_click(cx, main, ("device", 0usize)).unwrap()
    }

    #[gpui_kit::test]
    fn sections_fold_and_the_search_finds_names_in_all_of_them(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        let window = window_of_a1(cx, &fake);
        let shown = |cx: &mut TestAppContext| {
            act(cx, window, |w, _| {
                let sections = ["WDM", "KS", "MME", "ASIO"];
                sections.map(|section| (0..5usize).map_while(|i| w.try_find((section, i))).count())
            })
        };
        assert_eq!(shown(cx), [2, 1, 0, 1]);
        act(cx, window, |w, cx| w.click("WDM", cx));
        assert_eq!(shown(cx), [0, 1, 0, 1]);
        // A search also opens folded sections, and leaves out those without a match.
        act(cx, window, |w, cx| {
            w.click("search", cx);
            w.input("speak", cx);
        });
        assert_eq!(shown(cx), [1, 1, 0, 0]);
        act(cx, window, |w, cx| {
            assert!(w.try_find("ASIO").is_none() && w.try_find("nothing").is_none());
            w.input("xyz", cx);
        });
        assert_eq!(shown(cx), [0; 4]);
        act(cx, window, |w, cx| {
            assert!(w.try_find("nothing").is_some());
            w.press("ctrl-a", cx);
            w.press("backspace", cx);
        });
        assert_eq!(shown(cx), [0, 1, 0, 1]);
        act(cx, window, |w, cx| w.click("WDM", cx));
        assert_eq!(shown(cx), [2, 1, 0, 1]);
        assert_eq!(fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn asio_inputs_are_patched_only_while_a1_plays_on_asio(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        fake.put_text("Bus[0].device.name", "Speakers");
        fake.put("Bus[0].device.type", Kind::Wdm as u8 as f32);
        fake.put("patch.asio[0]", 1.0);
        let window = window_of_a1(cx, &fake);
        act(cx, window, |w, _| {
            assert!(w.try_find(("patch", 0usize)).is_none() && w.try_find("asio-strips").is_none());
        });
        fake.put_text("Bus[0].device.name", "Interface");
        fake.put("Bus[0].device.type", Kind::Asio as u8 as f32);
        advance(cx, 100);
        act(cx, window, |w, _| {
            assert_eq!(w.find(("patch", 0usize)).label(), Some("IN 1 left, ASIO input 1"));
            assert_eq!(w.find(("patch", 9usize)).label(), Some("IN 5 right, ASIO input -"));
            assert!(w.try_find(("patch", 10usize)).is_none());
            let warning = "Another kind of device than ASIO takes the ASIO inputs from Hardware In 1.";
            assert_eq!(w.find("asio-strips").label(), Some(warning));
            // Between the chosen device and the next section.
            let top = |id: ElementId| w.find(id).bounds().top();
            let places = [top(("ASIO", 0usize).into()), top(("patch", 0usize).into()), top("WDM".into())];
            assert!(places.is_sorted(), "{places:?}");
        });
        for input in ["1", "2", "0"] {
            act(cx, window, |w, cx| w.click(("patch", 3usize), cx));
            for _ in 0..3 {
                advance(cx, 20);
                fake.tick(20);
            }
            assert_eq!(fake.take_writes(), [format!("patch.asio[3]={input}")]);
        }
        // A change made in Voicemeeter.
        fake.put("patch.asio[3]", 2.0);
        advance(cx, 100);
        act(cx, window, |w, _| assert_eq!(w.find(("patch", 3usize)).label(), Some("IN 2 right, ASIO input 2")));
        assert_eq!(fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn the_window_can_be_used_with_the_keyboard(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        fake.put_text("Bus[3].device.name", "Old");
        let main = open(cx, fake.clone(), 1900., 1000.);
        advance(cx, 300);
        let before = cx.windows();
        act(cx, main, |w, cx| press_on(w, ("device", 3usize), "enter", cx));
        advance(cx, 100);
        let window = cx.windows().into_iter().find(|window| !before.contains(window)).unwrap();
        act(cx, window, |w, cx| press_on(w, "no-device", "enter", cx));
        advance(cx, 100);
        assert_eq!(fake.take_writes(), ["Bus[3].device.wdm="]);
    }

    #[gpui_kit::test]
    fn only_the_name_and_the_device_react_to_a_right_click(cx: &mut TestAppContext) {
        let main = open(cx, Arc::new(Fake::potato()), 1900., 1000.);
        advance(cx, 300);
        for line in [0usize, 8] {
            assert!(right_click(cx, main, ("mute", line)).is_none());
            assert!(right_click(cx, main, ("effects", line)).is_none());
            assert!(right_click(cx, main, ("heading-format", line)).is_none());
            assert!(right_click(cx, main, ("name", line)).is_some());
        }
        act(cx, main, |w, _| assert!(w.try_find(("device", 5usize)).is_none(), "B1 has no device"));
    }
}
