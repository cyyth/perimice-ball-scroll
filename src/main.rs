mod config;
mod engine;

use adw::prelude::*;
use config::{Config, AXES, BUTTONS, CONNECTIONS, MODES};
use engine::{Shared, Status};
use gtk::{gio, glib};
use std::{cell::Cell, fs, process::Command, sync::atomic::{AtomicBool, Ordering}, sync::Arc, thread};

const APP_ID: &str = "io.github.cyyth.PerimiceBallScroll";
const SETUP: &str = include_str!("../setup.sh");
const RULES: &str = include_str!("../data/70-perimice-ball-scroll.rules");
static SETUP_RUNNING: AtomicBool = AtomicBool::new(false);

fn main() -> glib::ExitCode {
    let hidden = std::env::args().any(|a| a == "--hidden"); // autostart: top bar icon only
    let app = adw::Application::builder().application_id(APP_ID).build();
    let shared = Arc::new(Shared::new(config::load()));

    let s = shared.clone();
    app.connect_startup(move |app| {
        std::mem::forget(app.hold()); // keep running in the top bar with no window open
        let engine = s.clone();
        thread::spawn(move || engine::run(&engine));
        spawn_tray(&s);
    });
    let first = Cell::new(true);
    app.connect_activate(move |app| {
        if first.replace(false) && hidden {
            return;
        }
        show_settings(app, &shared);
    });
    app.run_with_args(&["perimice-ball-scroll"]) // --hidden is ours, not a GTK option
}

// ---------- top bar icon ----------

struct Tray { scrolling: bool }

impl ksni::Tray for Tray {
    fn id(&self) -> String { "perimice-ball-scroll".into() }
    fn title(&self) -> String { "PeriMice Ball Scroll".into() }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> { vec![circle(32, self.scrolling)] }
    fn activate(&mut self, _x: i32, _y: i32) { on_main(|app| app.activate()) }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem { label: "Settings".into(), activate: Box::new(|_| on_main(|a| a.activate())), ..Default::default() }.into(),
            StandardItem { label: "Quit".into(), activate: Box::new(|_| on_main(|a| a.quit())), ..Default::default() }.into(),
        ]
    }
}

/// Runs `f` on the GTK main thread (the tray lives on its own thread).
fn on_main(f: impl FnOnce(&gio::Application) + Send + 'static) {
    glib::MainContext::default().invoke(move || {
        if let Some(app) = gio::Application::default() {
            f(&app)
        }
    });
}

/// White ring; filled while scroll mode is on. ARGB32, anti-aliased edges.
fn circle(size: i32, filled: bool) -> ksni::Icon {
    let c = size as f64 / 2.0;
    let r = c - 1.5;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let d = ((x as f64 + 0.5 - c).powi(2) + (y as f64 + 0.5 - c).powi(2)).sqrt();
            let outer = (r - d + 0.5).clamp(0.0, 1.0);
            let a = if filled { outer } else { outer.min((d - (r - 3.0) + 0.5).clamp(0.0, 1.0)) };
            data.extend_from_slice(&[(a * 255.0) as u8, 255, 255, 255]);
        }
    }
    ksni::Icon { width: size, height: size, data }
}

fn spawn_tray(shared: &Shared) {
    use ksni::blocking::TrayMethods;
    match (Tray { scrolling: false }).spawn() {
        Ok(handle) => {
            *shared.on_scroll.lock().unwrap() = Some(Box::new(move |on| {
                handle.update(|t| t.scrolling = on);
            }))
        }
        Err(e) => eprintln!("perimice-ball-scroll: no top bar icon ({e}); is the AppIndicator extension enabled?"),
    }
}

// ---------- settings window ----------

fn show_settings(app: &adw::Application, shared: &Arc<Shared>) {
    if let Some(w) = app.windows().first() {
        w.present();
        return;
    }
    let cfg = shared.config.lock().unwrap().clone();

    let status = adw::ActionRow::builder().title("Mouse").build();
    let setup = gtk::Button::builder().label("Set Up…").valign(gtk::Align::Center).css_classes(["suggested-action"]).build();
    setup.connect_clicked(|b| {
        b.set_sensitive(false);
        SETUP_RUNNING.store(true, Ordering::Relaxed);
        // pkexec shows the password prompt; run off the UI thread so the window stays responsive.
        thread::spawn(|| {
            let _ = Command::new("pkexec").args(["sh", "-c", SETUP, "sh", RULES]).status();
            SETUP_RUNNING.store(false, Ordering::Relaxed);
        });
    });
    status.add_suffix(&setup);
    refresh_status(&status, &setup, &shared.status.lock().unwrap());
    glib::timeout_add_seconds_local(
        1,
        glib::clone!(#[weak] status, #[weak] setup, #[strong] shared, #[upgrade_or] glib::ControlFlow::Break, move || {
            refresh_status(&status, &setup, &shared.status.lock().unwrap());
            glib::ControlFlow::Continue
        }),
    );

    let speed = adw::SpinRow::with_range(1.0, 60.0, 1.0);
    speed.set_title("Speed");
    speed.set_value(cfg.speed);
    speed.connect_value_notify(edit(shared, |c, r: &adw::SpinRow| c.speed = r.value()));

    let accel = adw::SpinRow::with_range(0.0, 3.0, 0.1);
    accel.set_title("Acceleration");
    accel.set_subtitle("0 = constant speed");
    accel.set_digits(1);
    accel.set_value(cfg.accel);
    accel.connect_value_notify(edit(shared, |c, r: &adw::SpinRow| c.accel = (r.value() * 10.0).round() / 10.0));

    let axis = combo("Direction", &AXES, AXES.iter().position(|a| a.0 == cfg.axis));
    axis.connect_selected_notify(edit(shared, |c, r: &adw::ComboRow| c.axis = AXES[r.selected() as usize].0));

    let reverse = adw::SwitchRow::builder().title("Reverse scrolling").subtitle("Content follows the ball, like a touchpad").active(cfg.reverse).build();
    reverse.connect_active_notify(edit(shared, |c, r: &adw::SwitchRow| c.reverse = r.is_active()));

    let button = combo("Button", &BUTTONS, BUTTONS.iter().position(|b| b.0 == cfg.button));
    button.set_subtitle("What the DPI button is mapped to in the Perixx configurator");
    button.connect_selected_notify(edit(shared, |c, r: &adw::ComboRow| c.button = BUTTONS[r.selected() as usize].0));

    let mode = combo("Mode", &MODES, MODES.iter().position(|m| m.0 == cfg.mode));
    mode.connect_selected_notify(edit(shared, |c, r: &adw::ComboRow| c.mode = MODES[r.selected() as usize].0));

    let connection = combo("Connection", &CONNECTIONS, CONNECTIONS.iter().position(|m| m.0 == cfg.connection));
    connection.connect_selected_notify(edit(shared, |c, r: &adw::ComboRow| c.connection = CONNECTIONS[r.selected() as usize].0));

    let autostart = glib::user_config_dir().join(format!("autostart/{APP_ID}.desktop"));
    let login = adw::SwitchRow::builder().title("Start at login").active(autostart.exists()).build();
    login.connect_active_notify(move |r| {
        let result = if r.is_active() {
            let exe = std::env::current_exe().unwrap();
            let entry = format!(
                "[Desktop Entry]\nType=Application\nName=PeriMice Ball Scroll\nExec=\"{}\" --hidden\nIcon={APP_ID}\nX-GNOME-Autostart-enabled=true\n",
                exe.display()
            );
            fs::create_dir_all(autostart.parent().unwrap()).and_then(|_| fs::write(&autostart, entry))
        } else {
            fs::remove_file(&autostart)
        };
        if let Err(e) = result {
            eprintln!("perimice-ball-scroll: autostart: {e}");
        }
    });

    let page = adw::PreferencesPage::new();
    page.add(&group("Status", &[status.upcast_ref()]));
    page.add(&group("Scrolling", &[speed.upcast_ref(), accel.upcast_ref(), axis.upcast_ref(), reverse.upcast_ref()]));
    page.add(&group("Activation", &[button.upcast_ref(), mode.upcast_ref()]));
    page.add(&group("General", &[connection.upcast_ref(), login.upcast_ref()]));

    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&page));
    adw::ApplicationWindow::builder()
        .application(app)
        .title("PeriMice Ball Scroll")
        .default_width(480)
        .default_height(680)
        .content(&view)
        .build()
        .present();
}

fn refresh_status(row: &adw::ActionRow, setup: &gtk::Button, status: &Status) {
    row.set_subtitle(match status {
        Status::NeedsSetup => "Needs permission to use the mouse",
        Status::NotConnected => "Not connected",
        Status::Busy => "In use by another program (is another copy running?)",
        Status::Connected("Bluetooth") => "Connected via Bluetooth",
        Status::Connected(_) => "Connected via 2.4 GHz dongle",
    });
    setup.set_visible(*status == Status::NeedsSetup);
    setup.set_sensitive(!SETUP_RUNNING.load(Ordering::Relaxed)); // re-enable if the password prompt was cancelled
}

/// Change handler that updates the shared config and saves it.
fn edit<W>(shared: &Arc<Shared>, f: impl Fn(&mut Config, &W) + 'static) -> impl Fn(&W) + 'static {
    let shared = shared.clone();
    move |w| {
        let mut c = shared.config.lock().unwrap();
        f(&mut c, w);
        config::save(&c);
    }
}

fn combo<T>(title: &str, items: &[(T, &str)], selected: Option<usize>) -> adw::ComboRow {
    let names: Vec<&str> = items.iter().map(|i| i.1).collect();
    adw::ComboRow::builder()
        .title(title)
        .model(&gtk::StringList::new(&names))
        .selected(selected.unwrap_or(0) as u32)
        .build()
}

fn group(title: &str, rows: &[&gtk::Widget]) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder().title(title).build();
    for r in rows {
        g.add(*r);
    }
    g
}
