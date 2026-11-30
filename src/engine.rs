//! Grabs the mouse, passes its input through a virtual device, and turns
//! trackball motion into scrolling while scroll mode is on.
use crate::config::{Axis, Config, Connection, Mode};
use evdev::{uinput::VirtualDevice, AttributeSet, BusType, Device, InputEvent, KeyCode, RelativeAxisCode};
use std::{fs, io, os::fd::AsRawFd, sync::Mutex, thread, time::Duration};

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const REL_HWHEEL: u16 = 6;
const REL_WHEEL: u16 = 8;
const REL_WHEEL_HI_RES: u16 = 11;
const REL_HWHEEL_HI_RES: u16 = 12;

#[derive(Clone, PartialEq)]
pub enum Status { NeedsSetup, NotConnected, Busy, Connected(&'static str) }

pub struct Shared {
    pub config: Mutex<Config>,
    pub status: Mutex<Status>,
    /// Called with the new scroll-mode state (updates the top bar icon).
    pub on_scroll: Mutex<Option<Box<dyn Fn(bool) + Send>>>,
}

impl Shared {
    pub fn new(config: Config) -> Self {
        Shared { config: Mutex::new(config), status: Mutex::new(Status::NotConnected), on_scroll: Mutex::new(None) }
    }
    fn notify(&self, on: bool) {
        if let Some(f) = &*self.on_scroll.lock().unwrap() {
            f(on)
        }
    }
}

pub fn run(shared: &Shared) {
    loop {
        if let Some(status) = session(shared) {
            *shared.status.lock().unwrap() = status;
            thread::sleep(Duration::from_secs(2));
        }
    }
}

fn wanted(d: &Device, c: Connection) -> bool {
    let id = d.input_id();
    let bus_ok = match c {
        Connection::Auto => true,
        Connection::Dongle => id.bus_type() == BusType::BUS_USB,
        Connection::Bluetooth => id.bus_type() == BusType::BUS_BLUETOOTH,
    };
    let has_rel_x = d.supported_relative_axes().is_some_and(|r| r.contains(RelativeAxisCode::REL_X));
    id.vendor() == 0x2a7f && id.product() == 0x0822 && bus_ok && (has_rel_x || d.supported_keys().is_some())
}

fn virtual_device(devs: &[Device]) -> io::Result<VirtualDevice> {
    let mut keys = AttributeSet::<KeyCode>::new();
    let mut rels = AttributeSet::<RelativeAxisCode>::new();
    for d in devs {
        d.supported_keys().into_iter().flat_map(|s| s.iter()).for_each(|k| keys.insert(k));
        d.supported_relative_axes().into_iter().flat_map(|s| s.iter()).for_each(|r| rels.insert(r));
    }
    for r in [REL_WHEEL, REL_HWHEEL, REL_WHEEL_HI_RES, REL_HWHEEL_HI_RES] {
        rels.insert(RelativeAxisCode(r));
    }
    VirtualDevice::builder()?.name("PERIMICE-822 (PeriMice Ball Scroll)").with_keys(&keys)?.with_relative_axes(&rels)?.build()
}

/// Runs until the mouse goes away or the connection setting changes.
/// Returns the status to show, or None to rescan immediately.
fn session(shared: &Shared) -> Option<Status> {
    let connection = shared.config.lock().unwrap().connection;
    if fs::OpenOptions::new().write(true).open("/dev/uinput").is_err() {
        return Some(Status::NeedsSetup);
    }
    // enumerate() silently skips devices we can't open, so check whether the kernel sees the mouse.
    let mut devs: Vec<Device> = evdev::enumerate().map(|(_, d)| d).filter(|d| wanted(d, connection)).collect();
    if devs.is_empty() {
        let seen = fs::read_to_string("/proc/bus/input/devices").is_ok_and(|s| s.contains("Vendor=2a7f Product=0822"));
        return Some(if seen && connection == Connection::Auto { Status::NeedsSetup } else { Status::NotConnected });
    }
    let Ok(mut out) = virtual_device(&devs) else { return Some(Status::NeedsSetup) };
    for d in &mut devs {
        // Dropping `devs` on return closes the fds, which releases the grab.
        if d.grab().is_err() {
            return Some(Status::Busy);
        }
        let _ = d.set_nonblocking(true);
    }
    let bus = if devs[0].input_id().bus_type() == BusType::BUS_BLUETOOTH { "Bluetooth" } else { "2.4 GHz dongle" };
    *shared.status.lock().unwrap() = Status::Connected(bus);

    let mut scroll = false;
    let mut acc = [Accum::default(), Accum::default()]; // vertical, horizontal
    let mut frame: Vec<InputEvent> = Vec::new();
    let end = |scroll: bool, status| {
        if scroll {
            shared.notify(false)
        }
        status
    };
    loop {
        let cfg = shared.config.lock().unwrap().clone();
        if cfg.connection != connection {
            return end(scroll, None);
        }
        let mut fds: Vec<libc::pollfd> =
            devs.iter().map(|d| libc::pollfd { fd: d.as_raw_fd(), events: libc::POLLIN, revents: 0 }).collect();
        // 500 ms timeout so a changed connection setting is noticed while the mouse is idle.
        if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, 500) } <= 0 {
            continue;
        }
        for (i, p) in fds.iter().enumerate() {
            if p.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
                return end(scroll, Some(Status::NotConnected));
            }
            if p.revents & libc::POLLIN == 0 {
                continue;
            }
            let events: Vec<InputEvent> = match devs[i].fetch_events() {
                Ok(it) => it.collect(),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                Err(_) => return end(scroll, Some(Status::NotConnected)),
            };
            for ev in events {
                match (ev.event_type().0, ev.code()) {
                    (EV_KEY, c) if c == cfg.button => {
                        let on = match cfg.mode {
                            Mode::Toggle => scroll ^ (ev.value() == 1),
                            Mode::Hold => ev.value() != 0,
                        };
                        if on != scroll {
                            scroll = on;
                            acc = Default::default();
                            shared.notify(on);
                        }
                    }
                    (EV_REL, code @ (REL_X | REL_Y)) if scroll => {
                        let vertical = code == REL_Y;
                        let allowed = cfg.axis == Axis::Both || (cfg.axis == Axis::Vertical) == vertical;
                        if !allowed {
                            continue; // keep the pointer still while scrolling
                        }
                        let (a, hi, lo, sign) = if vertical {
                            (&mut acc[0], REL_WHEEL_HI_RES, REL_WHEEL, -1.0) // ball up = scroll up
                        } else {
                            (&mut acc[1], REL_HWHEEL_HI_RES, REL_HWHEEL, 1.0)
                        };
                        let sign = if cfg.reverse { -sign } else { sign };
                        let (h, n) = a.push(sign * scroll_amount(ev.value(), cfg.speed, cfg.accel));
                        if h != 0 {
                            frame.push(InputEvent::new(EV_REL, hi, h));
                        }
                        if n != 0 {
                            frame.push(InputEvent::new(EV_REL, lo, n));
                        }
                    }
                    (EV_SYN, 0) => {
                        if !frame.is_empty() {
                            let _ = out.emit(&frame); // emit() appends its own SYN_REPORT
                            frame.clear();
                        }
                    }
                    (EV_KEY | EV_REL, _) => frame.push(ev),
                    _ => {}
                }
            }
        }
    }
}

/// Hi-res wheel units for one trackball report.
fn scroll_amount(delta: i32, speed: f64, accel: f64) -> f64 {
    let d = delta as f64;
    d * speed * (1.0 + accel * d.abs() / 10.0)
}

/// Carries fractions over between reports: fractional hi-res units, and hi-res units toward whole notches.
#[derive(Default)]
struct Accum { hires: f64, notch: i32 }

impl Accum {
    /// Returns (hi-res units, whole notches) to emit.
    fn push(&mut self, amt: f64) -> (i32, i32) {
        self.hires += amt;
        let h = self.hires.trunc();
        self.hires -= h;
        self.notch += h as i32;
        let n = self.notch / 120; // truncates toward zero, so both directions behave the same
        self.notch -= n * 120;
        (h as i32, n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accum() {
        let mut a = Accum::default();
        assert_eq!(a.push(100.5), (100, 0));
        assert_eq!(a.push(30.0), (30, 1)); // 130.5 total: one notch, 10 left over
        assert_eq!(a.push(-140.5), (-140, -1)); // carried 0.5 makes it -140; 10 - 140 = -130: one notch
        let mut b = Accum::default();
        assert_eq!(b.push(-130.0), (-130, -1));
    }

    #[test]
    fn accel() {
        assert_eq!(scroll_amount(5, 8.0, 0.0), 40.0);
        assert_eq!(scroll_amount(-10, 2.0, 1.0), -40.0);
    }
}
