//! Vehicles the player saved: their model, colour, fitted parts and engine power, kept in the mod's
//! own store. The game doesn't know of them, so one that is picked is made anew.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use viper::{Game, Model, Result, Vehicle};
use viper_rt::command::Args;

const KEY: &str = "garage";
pub const MOST: usize = 40;
/// The game's own commands that say whose a vehicle is, each `(Vehicle, BOOL)`, and what they get.
const OWNED: [(u64, bool); 5] = [
    // SET_VEHICLE_IS_STOLEN
    (0x200D_A365_93CD_037E, false),
    // SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER
    (0x12C6_863A_44A5_C057, true),
    // SET_VEHICLE_IS_CONSIDERED_BY_PLAYER
    (0x93A7_DA1A_AB7F_F2C7, true),
    // SET_VEHICLE_CAN_SAVE_IN_GARAGE
    (0x644F_AD83_099B_CA80, true),
    // SET_VEHICLE_NEEDS_TO_BE_HOTWIRED
    (0xE0EF_4FFB_6A7C_23C7, false),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    /// Stays the same while others are removed.
    pub id: u32,
    pub model: u64,
    pub tint: Option<(u8, u8, u8)>,
    pub items: Vec<u32>,
    pub power: f32,
}

impl Saved {
    fn same_look(&self, o: &Saved) -> bool {
        (self.model, self.tint, &self.items, self.power) == (o.model, o.tint, &o.items, o.power)
    }

    fn write(&self) -> String {
        let tint = self.tint.map_or_else(|| String::from("-"), |(r, g, b)| format!("{r:02x}{g:02x}{b:02x}"));
        let mut s = format!("{}/{:016x}/{tint}/{:.1}/", self.id, self.model, self.power);
        for (i, item) in self.items.iter().enumerate() {
            s.push_str(&format!("{}{item:08x}", if i > 0 { "," } else { "" }));
        }
        s
    }

    fn read(s: &str) -> Option<Saved> {
        let mut parts = s.split('/');
        let id = parts.next()?.parse().ok()?;
        let model = u64::from_str_radix(parts.next()?, 16).ok()?;
        let tint = match parts.next()? {
            "-" => None,
            t => {
                let v = u32::from_str_radix(t, 16).ok().filter(|_| t.len() == 6)?;
                Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
            }
        };
        let power = parts.next()?.parse().ok().filter(|p: &f32| p.is_finite())?;
        let items = parts.next()?.split(',').filter(|i| !i.is_empty()).map(|i| u32::from_str_radix(i, 16).ok()).collect::<Option<_>>()?;
        Some(Saved { id, model, tint, items, power })
    }
}

/// What saving did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Done {
    New,
    Updated,
    Already,
    Full,
}

/// Adds one, or updates the one `of` when the vehicle was brought from here. Returns its id too.
fn add(all: &mut Vec<Saved>, mut new: Saved, of: Option<u32>) -> (Done, u32) {
    if let Some(s) = all.iter().find(|s| s.same_look(&new)) {
        return (Done::Already, s.id);
    }
    if let Some(s) = all.iter_mut().find(|s| Some(s.id) == of && s.model == new.model) {
        new.id = s.id;
        *s = new;
        return (Done::Updated, s.id);
    }
    if all.len() >= MOST {
        return (Done::Full, 0);
    }
    new.id = all.iter().map(|s| s.id).max().unwrap_or(0) + 1;
    let id = new.id;
    all.push(new);
    (Done::New, id)
}

pub fn all(g: &Game<'_>) -> Vec<Saved> {
    g.store().get(KEY).unwrap_or_default().split_whitespace().filter_map(Saved::read).collect()
}

fn keep(g: &Game<'_>, all: &[Saved]) -> Result<()> {
    let text: Vec<String> = all.iter().map(Saved::write).collect();
    g.store().set(KEY, text.join(" "))?;
    g.store().save()
}

/// Tells the game that a vehicle is the player's: not stolen, and may be left in a garage.
fn own(g: &Game<'_>, v: &Vehicle<'_>) -> Result<()> {
    let h = v.handle()?;
    let done = OWNED.iter().filter(|(command, on)| {
        let mut a = Args::new();
        a.handle(h).bool(*on);
        // SAFETY: each of them takes a vehicle and a bool, and returns nothing.
        unsafe { g.call_by_hash(*command, &a, 0) }.is_some()
    });
    viper::log!("garage: the game was told it's owned, {} of {}", done.count(), OWNED.len());
    Ok(())
}

fn look_of(v: &Vehicle<'_>) -> Result<Saved> {
    Ok(Saved {
        id: 0,
        model: v.model()?.hash(),
        tint: v.tint().ok(),
        items: v.custom_items()?.iter().filter(|i| i.installed).map(|i| i.hash).collect(),
        power: v.power_percent().ok().filter(|p| p.is_finite() && p.abs() > 0.5).map_or(0.0, |p| (p * 10.0) as i32 as f32 / 10.0),
    })
}

fn look_key(number: u64) -> String {
    format!("look.{number:016x}")
}

/// Remembers what one of the player's own cars looks like, for when it is too far away to come itself.
pub fn see(g: &Game<'_>, number: u64, v: &Vehicle<'_>) -> Result<()> {
    let look = look_of(v)?;
    // Without a colour it isn't all there yet.
    if look.tint.is_none() || self::look(g, number).is_some_and(|l| l.same_look(&look)) {
        return Ok(());
    }
    viper::log!("garage: own car {number:016x} looks like {}", look.write());
    g.store().set(&look_key(number), look.write())?;
    g.store().save()
}

pub fn look(g: &Game<'_>, number: u64) -> Option<Saved> {
    Saved::read(&g.store().get(&look_key(number))?)
}

/// Saves a vehicle as it is now.
pub fn save(g: &Game<'_>, v: &Vehicle<'_>, of: Option<u32>) -> Result<(Done, u32)> {
    let new = look_of(v)?;
    own(g, v)?;
    let mut all = all(g);
    let done = add(&mut all, new.clone(), of);
    if matches!(done.0, Done::New | Done::Updated) {
        keep(g, &all)?;
    }
    viper::log!("garage: {:?} of {}: {}", done, all.len(), new.write());
    Ok(done)
}

pub fn remove(g: &Game<'_>, id: u32) -> Result<()> {
    let mut all = all(g);
    all.retain(|s| s.id != id);
    viper::log!("garage: {id} removed, {} left", all.len());
    keep(g, &all)
}

/// Makes a new vehicle look and drive like the saved one.
pub fn dress(g: &Game<'_>, v: &Vehicle<'_>, s: &Saved) -> Result<()> {
    if v.model()? != Model::from_hash(s.model) {
        return Ok(());
    }
    own(g, v)?;
    for i in v.custom_items()?.iter().filter(|i| !i.installed && s.items.contains(&i.hash)) {
        v.add_custom_item(i.hash)?;
    }
    // What it came with and the saved one hadn't, where the saved parts didn't take its place.
    for i in v.custom_items()?.iter().filter(|i| i.installed && !s.items.contains(&i.hash)) {
        v.remove_custom_item(i.hash)?;
    }
    if let Some((r, gr, b)) = s.tint.filter(|&t| v.tint().ok() != Some(t)) {
        v.set_tint(r, gr, b)?;
    }
    if s.power != 0.0 {
        v.set_power_percent(s.power)?;
    }
    let now = v.custom_items()?;
    let fitted = now.iter().filter(|i| i.installed && s.items.contains(&i.hash)).count();
    let more = now.iter().filter(|i| i.installed).count() - fitted;
    viper::log!("garage: {} dressed: {fitted} of {} parts, {more} others, tint {:?} for {:?}", s.id, s.items.len(), v.tint(), s.tint);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(model: u64, tint: Option<(u8, u8, u8)>, items: &[u32]) -> Saved {
        Saved { id: 0, model, tint, items: items.into(), power: 0.0 }
    }

    #[test]
    fn what_is_written_is_read_again() {
        let mut full = car(0x65a4_6d35_b8a9_cfad, Some((255, 0, 7)), &[1, 0xffff_ffff]);
        (full.id, full.power) = (12, -7.5);
        for s in [full, car(1, None, &[])] {
            let text = s.write();
            assert!(!text.contains(char::is_whitespace));
            assert_eq!(Saved::read(&text), Some(s));
        }
        for bad in ["", "1", "1/zz/-/0/", "1/2/fff/0/", "1/2/-/x/", "1/2/-/NaN/", "1/2/-/0", "1/2/-/0/q"] {
            assert_eq!(Saved::read(bad), None, "{bad}");
        }
    }

    #[test]
    fn saving_adds_updates_or_leaves() {
        let mut all = Vec::new();
        assert_eq!(add(&mut all, car(5, None, &[1]), None), (Done::New, 1));
        assert_eq!(add(&mut all, car(5, None, &[1]), None), (Done::Already, 1));
        // The same model with other paint is another car, unless it is the saved one itself.
        assert_eq!(add(&mut all, car(5, Some((1, 2, 3)), &[1]), None), (Done::New, 2));
        assert_eq!(add(&mut all, car(5, None, &[1, 2]), Some(1)), (Done::Updated, 1));
        assert_eq!(all[0].items, [1, 2]);
        assert_eq!(add(&mut all, car(6, None, &[]), Some(1)), (Done::New, 3));
        all.remove(0);
        assert_eq!(add(&mut all, car(7, None, &[]), None), (Done::New, 4));
        for m in 100..200 {
            add(&mut all, car(m, None, &[]), None);
        }
        assert_eq!(all.len(), MOST);
        assert_eq!(add(&mut all, car(999, None, &[]), None).0, Done::Full);
    }
}
