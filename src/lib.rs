//! Call Vehicle: a menu to have your own vehicles brought to you, or any vehicle in the game put
//! next to you.

#![cfg_attr(not(test), no_std)]
#![cfg_attr(test, allow(dead_code))]

extern crate alloc;

mod boats;
mod cars;
mod garage;
/// Phone Dialer talks on the phone; here everything is a message.
mod glass {
    use crate::ui::Service;

    pub fn is_shown() -> bool {
        false
    }
    pub fn say(_: &str, _: &str) {}
    pub fn voice(_: Service) -> &'static str {
        ""
    }
}
mod ui {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[allow(dead_code)]
    pub enum Service {
        Police,
        Ambulance,
        Fire,
        Mechanic,
    }

    impl Service {
        pub fn name(self) -> &'static str {
            "Driver"
        }
    }
}
#[allow(dead_code)]
mod units;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::catalog::VehicleModel;
use viper::menu::{Event, Menu, MenuHandler, Page, Row};
use viper::{Blip, BlipType, Error, Flow, Game, Mod, Result, ScriptHandle, Vec3};
use viper_rt::math;

#[cfg(not(test))]
viper::register!(register);

const PAGE_MINE: u32 = 1;
const PAGE_MAKES: u32 = 2;
const PAGE_MODELS: u32 = 3;
const PAGE_BOATS: u32 = 4;
const PAGE_REMOVE: u32 = 5;
/// How far from the player a vehicle is put.
const NEAR: f32 = 9.0;
const FAR: f32 = 35.0;
/// As many vehicles stay; for one more, the oldest goes when it is empty and this far away.
const KEPT: usize = 3;
const LEFT: f32 = 60.0;
const OTHER: &str = "Other";

struct Placed {
    vehicle: ScriptHandle,
    blip: Option<Blip>,
    /// Which saved vehicle it is.
    saved: Option<u32>,
    /// Whether the mod made it. Only those are ever deleted.
    made: bool,
}

type Shared = Rc<RefCell<Vec<Placed>>>;

/// Runs on rails, where it can't be put down.
fn on_rails(name: &str) -> bool {
    let name = name.to_lowercase();
    name.split(|c: char| !c.is_alphanumeric())
        .any(|w| matches!(w, "train" | "tram" | "metro" | "subway" | "locomotive" | "railcar" | "boxcar" | "monorail" | "freight"))
}

fn make_of(m: &VehicleModel) -> &str {
    if m.make.is_empty() { OTHER } else { &m.make }
}

/// The makes and how many vehicles each has. Those without a make come last.
fn makes(all: &[VehicleModel]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for m in all {
        match out.iter_mut().find(|o| o.0 == make_of(m)) {
            Some(o) => o.1 += 1,
            None => out.push((String::from(make_of(m)), 1)),
        }
    }
    out.sort_by_key(|o| (o.0 == OTHER, o.0.to_lowercase()));
    out
}

/// What a row of the player's vehicles stands for.
#[derive(Clone, Copy, PartialEq)]
enum Pick {
    Boat(viper::Model),
    /// The page with all boats.
    Boats,
    Car(cars::Car),
    Saved(u32),
    /// The page to take saved ones off the list.
    Remove,
    Nothing,
}

struct VehicleMenu {
    units: units::Shared,
    placed: Shared,
    mine: Vec<Pick>,
    boats: Vec<viper::Model>,
    all: Vec<VehicleModel>,
    makes: Vec<(String, usize)>,
    /// What the page of one make shows.
    models: Vec<VehicleModel>,
    /// What the page to remove saved ones shows.
    saved: Vec<u32>,
}

impl VehicleMenu {
    /// The page's rows, and what each stands for.
    fn my_rows(&self, g: &Game<'_>) -> (Vec<Row>, Vec<Pick>) {
        let (mut rows, mut picks) = (Vec::new(), Vec::new());
        let saved = garage::all(g);
        for s in &saved {
            rows.push(Row::action(units::car_name(g, s.model)).detail("Saved").description("You saved this one. It is put near you with its paint and parts."));
            picks.push(Pick::Saved(s.id));
        }
        for boat in boats::mine(g) {
            let (text, far) = boats::row(g, boat);
            rows.push(Row::action(units::car_name(g, boat.hash())).detail(far).description(text));
            picks.push(Pick::Boat(boat));
        }
        rows.push(Row::submenu("Boats & Jet Skis").description("Every boat and jet ski in the game. The one you pick stays on this list."));
        picks.push(Pick::Boats);
        let owned = cars::owned();
        if owned.is_empty() {
            let text = if cars::looking() { "Looking for your cars..." } else { "No cars of yours found" };
            rows.push(Row::action(text).description("The game itself says which are yours. An impounded one may be missing."));
            picks.push(Pick::Nothing);
        }
        let at = g.player().and_then(|p| p.position()).ok();
        for c in owned {
            let car = cars::loaded(g, &c);
            let place = car.as_ref().and_then(|v| v.position().ok()).unwrap_or(c.at);
            let away = at.map_or(0.0, |a| a.distance(place));
            let far = if away < 1_000.0 { format!("{away:.0} m") } else { format!("{:.1} km", away / 1_000.0) };
            let text = if car.is_some() { "Someone drives it over to you." } else { "Far away, so one just like it is put near you." };
            rows.push(Row::action(units::car_name(g, c.model)).detail(far).description(text));
            picks.push(if boats::is_boat(c.model) { Pick::Boat(viper::Model::from_hash(c.model)) } else { Pick::Car(c) });
        }
        if !saved.is_empty() {
            rows.push(Row::submenu("Remove a Saved Vehicle").description("Takes one you saved off this list."));
            picks.push(Pick::Remove);
        }
        (rows, picks)
    }
}

impl MenuHandler for VehicleMenu {
    fn open(&mut self, g: &Game<'_>) -> Result<Page> {
        cars::refresh();
        let driving = g.player()?.vehicle()?.and_then(|v| v.model().ok()).map(|m| units::car_name(g, m.hash()));
        Ok(Page::new(
            0,
            "Call Vehicle",
            alloc::vec![
                Row::submenu("My Vehicles").description("The vehicles you own. Pick one to have it brought to you."),
                Row::action("Save This Vehicle")
                    .detail(driving.unwrap_or_else(|| "Get in one".into()))
                    .description("Keeps the vehicle you're in on My Vehicles, with its paint and parts. Save it again after changing it."),
                Row::submenu("All Vehicles").description("Every vehicle in the game, by make. Pick one and it is put near you."),
                Row::action("Call My Boat").detail(units::car_name(g, boats::mine(g)[0].hash())).description("Brings the boat you were in last, if it is close enough. If not, one of the same kind is put on the water near you."),
                Row::action("Send Driver Back").description("Calls off whoever is bringing your vehicle."),
            ],
        ))
    }

    fn event(&mut self, g: &Game<'_>, menu: &mut Menu, event: Event) -> Result<()> {
        let Event::Selected { page, row } = event else { return Ok(()) };
        match (page, row) {
            (0, 0) => {
                let (rows, picks) = self.my_rows(g);
                self.mine = picks;
                menu.push(Page::new(PAGE_MINE, "My Vehicles", rows));
            }
            (0, 1) => {
                menu.close();
                return save_this(&self.placed, g);
            }
            (0, 2) => {
                if self.all.is_empty() {
                    self.all = g.vehicle_models();
                    self.all.retain(|m| !m.name.is_empty() && !on_rails(&m.name));
                    self.makes = makes(&self.all);
                    viper::log!("{} vehicles of {} makes", self.all.len(), self.makes.len());
                }
                let rows = self.makes.iter().map(|(make, n)| Row::submenu(make.clone()).detail(format!("{n}"))).collect();
                menu.push(Page::new(PAGE_MAKES, "All Vehicles", rows));
            }
            (0, 3) => {
                menu.close();
                return call_boat(&self.placed, g, boats::mine(g)[0]);
            }
            (0, _) => {
                menu.close();
                units::send_home(&self.units, g);
            }
            (PAGE_MINE, _) => match self.mine.get(row) {
                Some(Pick::Boat(b)) => {
                    menu.close();
                    return call_boat(&self.placed, g, *b);
                }
                Some(Pick::Boats) => {
                    let all = boats::all(g);
                    self.boats = all.iter().map(|b| b.0).collect();
                    let rows = all.into_iter().map(|b| Row::action(b.1).description("Put on the water near you, and kept on your list."));
                    menu.push(Page::new(PAGE_BOATS, "Boats & Jet Skis", rows.collect()));
                }
                Some(Pick::Car(car)) => {
                    menu.close();
                    return if units::bring(&self.units, g, car)? { Ok(()) } else { call_copy(&self.placed, g, car) };
                }
                Some(&Pick::Saved(id)) => {
                    menu.close();
                    return call_saved(&self.placed, g, id);
                }
                Some(Pick::Remove) => {
                    let all = garage::all(g);
                    self.saved = all.iter().map(|s| s.id).collect();
                    let rows = all.iter().map(|s| Row::action(units::car_name(g, s.model)).description("Takes it off your list. One that is out stays where it is."));
                    menu.push(Page::new(PAGE_REMOVE, "Remove a Saved Vehicle", rows.collect()));
                }
                _ => {}
            },
            (PAGE_REMOVE, _) => {
                let Some(&id) = self.saved.get(row) else { return Ok(()) };
                menu.close();
                garage::remove(g, id)?;
                not_saved(&self.placed, id);
                return g.notify("It's off your list.");
            }
            (PAGE_BOATS, _) => {
                let Some(&boat) = self.boats.get(row) else { return Ok(()) };
                menu.close();
                boats::remember(g, boat);
                return call_boat(&self.placed, g, boat);
            }
            (PAGE_MAKES, _) => {
                let Some((make, _)) = self.makes.get(row) else { return Ok(()) };
                self.models = self.all.iter().filter(|m| make_of(m) == make).cloned().collect();
                let rows = self.models.iter().map(|m| Row::action(m.name.clone()).description("Put near you, empty. Save first if you care about this session.")).collect();
                menu.push(Page::new(PAGE_MODELS, make.clone(), rows));
            }
            (PAGE_MODELS, _) => {
                let Some(m) = self.models.get(row).cloned() else { return Ok(()) };
                menu.close();
                return place(&self.placed, g, m, None, None);
            }
            _ => {}
        }
        Ok(())
    }

    fn tick(&mut self, g: &Game<'_>, menu: &mut Menu) {
        // The search may end while the page is up.
        let Some(page) = menu.page_mut().filter(|p| p.id == PAGE_MINE && self.mine.contains(&Pick::Nothing)) else { return };
        if !cars::looking() {
            let (rows, picks) = self.my_rows(g);
            if picks != self.mine || page.rows.iter().any(|r| r.label.starts_with("Looking")) {
                self.mine = picks;
                page.set_rows(rows);
            }
        }
    }
}

/// Where to put a vehicle: on dry ground, or out on the water when there is no such place.
fn spot(g: &Game<'_>, at: Vec3) -> Option<(Vec3, f32)> {
    units::road_spot(g, at, NEAR, FAR).or_else(|| units::road_spot(g, at, NEAR, 3.0 * FAR)).or_else(|| {
        (0..12).find_map(|i| {
            let p = at + math::forward(i as f32 * 0.52) * 15.0;
            let w = g.water_height(p).ok().flatten()?;
            ((w - at.z).abs() < 6.0).then(|| (Vec3::new(p.x, p.y, w + 0.5), i as f32 * 0.52))
        })
    })
}

/// Brings the player's boat to them over the water, or puts one of its model there.
fn call_boat(placed: &Shared, g: &Game<'_>, model: viper::Model) -> Result<()> {
    let me = g.player()?;
    if me.vehicle()?.is_some_and(|v| v.model() == Ok(model)) {
        return g.notify("You're already in it.");
    }
    if boats::bring(g, model)? {
        return Ok(());
    }
    viper::log!("boats: {model} is not loaded, a new one");
    let known = g.vehicle_models().into_iter().find(|m| m.model == model);
    place(placed, g, known.ok_or(Error::UnknownModel)?, None, None)
}

/// No vehicle that is out stands for this saved one any more.
fn not_saved(placed: &Shared, id: u32) {
    placed.borrow_mut().iter_mut().filter(|p| p.saved == Some(id)).for_each(|p| p.saved = None);
}

/// Keeps the vehicle the player is in on their list.
fn save_this(placed: &Shared, g: &Game<'_>) -> Result<()> {
    let me = g.player()?;
    let Some(v) = me.vehicle()? else {
        return g.notify("Get in the vehicle you want to save first.");
    };
    let name = units::car_name(g, v.model()?.hash());
    if on_rails(&name) {
        return g.notify("This one can't be saved.");
    }
    let here = |p: &Placed| g.vehicle_from_handle(p.vehicle).is_some_and(|o| o.address() == v.address());
    let of = placed.borrow().iter().find(|p| here(p)).and_then(|p| p.saved);
    let (done, id) = garage::save(g, &v, of)?;
    if done == garage::Done::Full {
        return g.notify(&format!("You have {} saved already. Remove one first.", garage::MOST));
    }
    // From now on this very vehicle is the saved one, and picking it brings it.
    not_saved(placed, id);
    let mut all = placed.borrow_mut();
    match all.iter().position(|p| here(p)) {
        Some(i) => all[i].saved = Some(id),
        None => all.push(Placed { vehicle: v.handle()?, blip: None, saved: Some(id), made: false }),
    }
    drop(all);
    g.notify(&match done {
        garage::Done::Updated => format!("{name} is saved as it is now."),
        garage::Done::Already => format!("{name} is on your list already."),
        _ => format!("{name} is saved. It's on My Vehicles now."),
    })
}

/// Brings a saved vehicle: itself while it is still around, and otherwise a new one that is the same.
fn call_saved(placed: &Shared, g: &Game<'_>, id: u32) -> Result<()> {
    let Some(s) = garage::all(g).into_iter().find(|s| s.id == id) else { return Ok(()) };
    call_like(placed, g, id, s.model, Some(s))
}

/// Brings one just like a car of the player's that the game has unloaded.
fn call_copy(placed: &Shared, g: &Game<'_>, car: &cars::Car) -> Result<()> {
    let look = garage::look(g, car.number).filter(|l| l.model == car.model);
    viper::log!("cars: one like {:016x} instead, its look is known: {}", car.number, look.is_some());
    // Saved ones count up from 1, so none of them has this one.
    call_like(placed, g, (car.number >> 32) as u32 | 1 << 31, car.model, look)
}

fn call_like(placed: &Shared, g: &Game<'_>, id: u32, model: u64, look: Option<garage::Saved>) -> Result<()> {
    let out = placed.borrow().iter().find(|p| p.saved == Some(id)).map(|p| p.vehicle);
    let out = out.and_then(|h| g.vehicle_from_handle(h));
    if let Some(v) = out.filter(|v| v.is_alive() && v.model().is_ok_and(|m| m.hash() == model)) {
        let me = g.player()?;
        if me.vehicle()?.is_some_and(|mine| mine.address() == v.address()) {
            return g.notify("You're already in it.");
        }
        if v.occupants()?.is_empty() {
            let at = me.position()?;
            let boat = boats::is_boat(model);
            let Some((to, heading)) = (if boat { boats::spot(g, at) } else { spot(g, at) }) else {
                return g.notify(if boat { boats::NO_WATER } else { "There is no room for a vehicle here." });
            };
            v.entity().set_position(to)?;
            v.entity().set_heading(heading)?;
            viper::log!("garage: {id} itself, to {:.1} {:.1} {:.1}", to.x, to.y, to.z);
            return g.notify(&format!("{} is near you.", units::car_name(g, model)));
        }
    }
    let known = g.vehicle_models().into_iter().find(|m| m.model.hash() == model);
    // The one before is some other vehicle from now on.
    not_saved(placed, id);
    place(placed, g, known.ok_or(Error::UnknownModel)?, Some(id), look)
}

/// Puts a vehicle near the player, with the look that is given. `id` tells which one it stands for.
fn place(placed: &Shared, g: &Game<'_>, m: VehicleModel, id: Option<u32>, look: Option<garage::Saved>) -> Result<()> {
    let (boat, at) = (boats::is_boat(m.model.hash()), g.player()?.position()?);
    let Some((to, heading)) = (if boat { boats::spot(g, at) } else { spot(g, at) }) else {
        return g.notify(if boat { boats::NO_WATER } else { "There is no room for a vehicle here." });
    };
    let label = m.label();
    g.notify(&format!("{label} is on its way."))?;
    let (placed, model) = (placed.clone(), m.model);
    let new = Rc::new(RefCell::new(None));
    let new1 = new.clone();
    g.sequence("call_vehicle")
        .then(move |g| {
            if !g.request_model(model)? {
                return Err(Error::ModelStreaming);
            }
            let r = g.spawn_vehicle(model, to, heading).and_then(|v| v.handle());
            viper::log!("{model} at {:.1} {:.1} {:.1}: {:?}", to.x, to.y, to.z, r.as_ref().map(|_| ()));
            *new1.borrow_mut() = r.ok();
            Ok(())
        })
        .wait(350)
        .then(move |g| {
            g.release_model(model);
            let Some((vehicle, v)) = new.borrow_mut().take().and_then(|h| Some((h, g.vehicle_from_handle(h)?))) else {
                return g.notify(&format!("{label} can't be put here."));
            };
            if let Some(s) = &look {
                if let Err(e) = garage::dress(g, &v, s) {
                    viper::log!("garage: {} not dressed: {e}", s.id);
                }
            }
            let blip = g.add_blip_on_vehicle(BlipType::CAR, &v).ok();
            if let Some(b) = blip {
                let _ = g.set_blip_style(b, BlipType::BLUE, true);
                let _ = g.set_blip_name(b, &label);
            }
            let mut all = placed.borrow_mut();
            all.push(Placed { vehicle, blip, saved: id, made: true });
            if all.len() > KEPT {
                let old = all.remove(0);
                forget(g, &old);
                let at = g.player()?.position()?;
                if let Some(v) = g.vehicle_from_handle(old.vehicle) {
                    if old.made && v.occupants()?.is_empty() && v.position()?.distance(at) > LEFT {
                        let _ = v.entity().delete();
                    }
                }
            }
            g.notify(&format!("{label} is near you, marked on the map."))
        })
        .start();
    Ok(())
}

fn forget(g: &Game<'_>, p: &Placed) {
    if let Some(b) = p.blip {
        let _ = g.remove_blip(b);
    }
}

fn register(m: &mut Mod) {
    m.author("Anonymize242").description("Have your own vehicles brought to you, or any vehicle in the game put next to you");
    let (units, placed) = (units::Shared::default(), Shared::default());
    m.mod_menu(VehicleMenu {
        units: units.clone(),
        placed: placed.clone(),
        mine: Vec::new(),
        boats: Vec::new(),
        all: Vec::new(),
        makes: Vec::new(),
        models: Vec::new(),
        saved: Vec::new(),
    });
    let (units1, placed1) = (units.clone(), placed.clone());
    m.on_start(move |g| {
        // A loaded game has nobody from before.
        units::clear(&units1, g);
        placed1.borrow_mut().drain(..).for_each(|p| forget(g, &p));
        let placed = placed1.clone();
        let placed2 = placed1.clone();
        let (mut rounds, mut last) = (0u32, 0);
        // What the player's own cars look like is seen while they are close by.
        g.every(2_000, move |g| {
            let owned = cars::owned();
            let mine = g.player().ok().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address())).unwrap_or(0);
            if owned.is_empty() && rounds % 5 == 1 || mine != last && mine != 0 {
                cars::refresh();
            }
            (rounds, last) = (rounds.wrapping_add(1), mine);
            for c in &owned {
                let Some(v) = cars::loaded(g, c) else { continue };
                let there = v.position().is_ok_and(|p| p.distance(c.at) < 12.0);
                let ours = placed2.borrow().iter().any(|p| g.vehicle_from_handle(p.vehicle).is_some_and(|o| o.address() == v.address()));
                if there && !ours {
                    let _ = garage::see(g, c.number, &v);
                }
            }
            Ok(Flow::Continue)
        });
        // The mark goes once the player got in, or the vehicle is gone.
        g.every(1_000, move |g| {
            let mine = g.player().ok().and_then(|p| {
                let v = p.vehicle().ok().flatten()?;
                if let Ok(m) = v.model() {
                    boats::remember(g, m);
                }
                Some(v.address())
            });
            placed.borrow_mut().retain_mut(|p| {
                let v = g.vehicle_from_handle(p.vehicle).map(|v| v.address());
                if v.is_none() || v == mine {
                    forget(g, p);
                    p.blip = None;
                }
                v.is_some()
            });
            Ok(Flow::Continue)
        });
        Ok(())
    });
    m.on_unload(move |g| {
        units::clear(&units, g);
        placed.borrow_mut().drain(..).for_each(|p| forget(g, &p));
        cars::stop();
        Ok(())
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use viper::Model;

    fn model(make: &str, name: &str) -> VehicleModel {
        VehicleModel { model: Model::from_hash(1), name: name.into(), make: make.into() }
    }

    #[test]
    fn makes_are_listed_once_and_those_without_last() {
        let all = [model("", "Dinghy"), model("Vapid", "Dominator"), model("Bravado", "Banshee"), model("Vapid", "Bullet")];
        let want: Vec<(String, usize)> = [("Bravado", 1), ("Vapid", 2), ("Other", 1)].map(|(m, n)| (m.into(), n)).into();
        assert_eq!(makes(&all), want);
        assert_eq!(all.iter().filter(|m| make_of(m) == "Vapid").count(), 2);
    }

    #[test]
    fn nothing_on_rails() {
        assert!(on_rails("Freight Train") && on_rails("Metro"));
        assert!(!on_rails("Banshee") && !on_rails("Trainer") && !on_rails("Metropolis"));
    }
}
