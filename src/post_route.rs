//! An earned first-person demonstration. Synthetic shelves are empty. No
//! wildlife, materials, movement, crops or time are injected. Even the
//! barrier is made with boards reclaimed on camera.
use super::*;
use crate::{
    leaf::{Offer, Order, Post, Sling},
    save,
    terrain::focus_box,
};
use glam::ivec3;

impl Voyage {
    pub(super) fn purl(&self) -> Result<Post> {
        self.c.g.post.context("No trusted skipper")
    }
    pub(super) fn greet(&mut self, n: usize) -> Result<()> {
        let at = self.purl()?.at(Vec3::ZERO) + Vec3::Y * 0.31;
        self.turn(at, n)
    }
    pub(super) fn post_whistle(&mut self) -> Result<()> {
        self.c.physical_key(ShiftLeft, true);
        self.tap(KeyP)?;
        self.c.physical_key(ShiftLeft, false);
        self.rest(8)
    }
    pub(super) fn log_post(&mut self, name: &str) -> Result<()> {
        let post = self.purl()?;
        let g = &self.c.g;
        self.note(&format!(
            "{}  /  Purl {:?} @ {:.3?}  /  {:?}  /  {} berries & {} braids in kit",
            name,
            post.order,
            post.at(Vec3::ZERO),
            post.sling,
            g.pack.count(Berry),
            g.pack.count(Ribbon)
        ));
        self.still(name)
    }
    fn leaf_save(&mut self, label: &str) -> Result<()> {
        let post = self.purl()?;
        let count = self.c.g.pack.count(Berry);
        let location = save::file(&self.folder.join("charted-shelves"), false);
        self.tap(Escape)?;
        self.rest(15)?;
        self.choose(Action::Return, Left)?;
        ensure!(self.c.g.pane == Pane::Title && self.c.g.records[0].is_some());
        let disk: serde_json::Value = serde_json::from_slice(&std::fs::read(&location)?)?;
        ensure!(
            serde_json::from_value::<Post>(disk["post"].clone())? == post
                && disk["revision"] == save::SCHEMA,
            "Saved skipper mismatch: {post:?} <> {:?}",
            disk["post"]
        );
        let receipt = self.folder.join(format!("{label}.json"));
        std::fs::copy(&location, receipt)?;
        self.still(label)?;
        self.rest(18)?;
        self.choose(Action::Start(false), Left)?;
        ensure!(
            self.c.g.pane == Pane::Play
                && self.purl()?.sling == post.sling
                && self.c.g.pack.count(Berry) == count
        );
        self.note("Reopened the same chart; sling and pack conserved.");
        Ok(())
    }
    pub(super) fn welcome_purl(&mut self, crop: IVec3) -> Result<()> {
        self.walk(0.5, 2.05)?;
        self.turn(focus_box(crop, Bush).0, 21)?;
        self.tap(KeyF)?;
        ensure!(self.c.g.pack.count(Berry) == 3 && self.c.g.world.get(crop) == Seedling);
        self.rest(15)?;
        self.still("crop-one")?;
        self.equip(Berry)?;
        self.rest(28)?;
        let p = self.c.g.player.p;
        let (index, at) = self
            .c
            .g
            .fauna
            .iter()
            .enumerate()
            .filter(|(_, a)| a.style == 0 && !a.resting)
            .min_by(|(_, a), (_, b)| {
                a.pos
                    .distance_squared(p)
                    .total_cmp(&b.pos.distance_squared(p))
            })
            .map(|(i, a)| (i, a.pos))
            .context("No wild skipper in sight")?;
        self.turn(at + Vec3::Y * 0.35, 25)?;
        self.rest(18)?;
        let at = self.c.g.fauna[index].pos;
        self.turn(at + Vec3::Y * 0.35, 9)?;
        ensure!(
            self.c.g.offer() == Some(Offer::Meet(index)),
            "Unreachable skipper at {at:?}, offer {:?}, hit {:?}",
            self.c.g.offer(),
            self.c.g.focus
        );
        self.still("first-contact")?;
        let herd = self.c.g.fauna.len();
        self.tap(KeyP)?;
        ensure!(
            self.c.g.fauna.len() + 1 == herd
                && self.c.g.pack.count(Berry) == 2
                && self.purl()?.sling == Sling::None
        );
        self.rest(7)?;
        self.log_post("open-palm")?;
        self.rest(20)?;
        self.greet(14)?;
        self.rest(26)?;
        self.log_post("the-brass-bell")?;
        self.post_whistle()?;
        self.rest(22)?;
        ensure!(self.purl()?.order == Order::Stay);

        Ok(())
    }
    pub(super) fn post_route(&mut self) -> Result<()> {
        let crop = ivec3(2, 16, 0);
        self.note(
            "Leaf Post  /  fresh disk chart 01; physical keys, motion, and drawn targets only.",
        );
        self.rest(25)?;
        self.choose(Action::Start(false), Left)?;
        self.rest(25)?;
        ensure!(self.c.g.pack.slots.iter().all(|s| s.empty()) && self.c.g.post.is_none());
        self.still("empty-belt")?;
        self.tap(KeyG)?;
        self.rest(33)?;
        self.still("notes-on-a-skipper")?;
        self.tap(KeyG)?;
        self.welcome_purl(crop)?;
        let anchor = self.purl()?.feet;
        let second = ivec3(1, 16, 1);
        self.turn(vec3(1.5, 15.99, 1.5), 18)?;
        self.c.physical_key(ShiftLeft, true);
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        self.c.physical_key(ShiftLeft, false);
        ensure!(
            self.c.g.world.get(second) == Seedling && self.c.g.pack.count(Berry) == 1,
            "New bed not planted; aim {:?}",
            self.c.g.focus
        );
        self.rest(14)?;
        self.log_post("one-to-sow")?;
        self.tap(Digit8)?;
        self.walk(-1.35, 2.1)?;
        self.turn(vec3(-6.5, 18.3, 3.5), 22)?;
        self.still("materials-in-the-wreck")?;
        for z in [2, 3] {
            self.harvest(ivec3(-3, 16, z), Rush)?;
        }
        ensure!(self.c.g.pack.count(Fibre) == 4);
        self.harvest(ivec3(-4, 16, 2), Cedar)?;
        self.craft(&[(3, 2), (0, 1)])?;
        ensure!(self.c.g.pack.count(Ribbon) == 2 && self.c.g.pack.count(Boards) == 4);
        self.equip(Ribbon)?;
        self.walk(0.5, 2.05)?;
        self.greet(26)?;
        self.rest(26)?;
        ensure!(
            self.purl()?.feet == anchor && self.c.g.offer() == Some(Offer::Tie),
            "Sling didn't line up: {:?} {:?}",
            self.purl()?,
            self.c.g.offer()
        );
        self.log_post("two-braids")?;
        self.tap(KeyP)?;
        self.rest(31)?;
        ensure!(self.purl()?.sling == Sling::Woven && self.c.g.pack.count(Ribbon) == 0);
        self.log_post("woven-empty-panniers")?;
        self.equip(Boards)?;
        self.walk(-3.55, 0.5)?;
        for z in [-2, -1, 0, 1] {
            self.place(ivec3(-2, 16, z), Boards)?;
        }
        self.rest(14)?;
        self.still("four-board-hurdle")?;
        self.post_whistle()?;
        ensure!(self.purl()?.order == Order::Heel);
        self.rest(22)?;
        self.greet(13)?;
        self.rest(28)?;
        self.log_post("crossing-the-yard")?;
        self.walk(-5.15, -1.62)?;
        self.rest(14)?;
        self.greet(24)?;
        self.rest(18)?;
        self.log_post("beyond-the-hurdle")?;
        let (pivot, extent) = focus_box(crop, Bush);
        let aim = pivot + Vec3::Y * extent.y * 0.92;
        self.turn(aim, 31)?;
        self.rest(6)?;
        self.still("growing-back")?;
        self.tap(KeyE)?;
        self.rest(23)?;
        self.still("seed-and-gift-paid")?;
        self.tap(KeyE)?;
        self.greet(26)?;
        self.rest(32)?;
        self.log_post("at-heel")?;
        self.turn(aim, 19)?;
        for _ in 0..800 {
            if self.c.g.world.get(crop) == Bush {
                break;
            }
            self.tick()?;
        }
        self.rest(18)?;
        ensure!(
            self.c.g.offer() == Some(Offer::Send(crop)),
            "Dispatch failed: {:?} {:?} {:?}",
            self.purl()?,
            self.c.g.offer(),
            self.c
                .g
                .world
                .ray(self.c.g.player.eye(), self.c.g.player.look(), 16.)
        );
        self.log_post("harvest-request")?;
        self.tap(KeyP)?;
        let mut vaulted = false;
        let mut plucked = false;
        for i in 0..180 {
            let post = self.purl()?;
            if !vaulted
                && (post.at(Vec3::ZERO).x + 1.5).abs() < 0.20
                && post.at(Vec3::ZERO).y > 16.98
            {
                self.log_post("on-the-hurdle")?;
                vaulted = true;
            }
            if !plucked && post.pluck() > 0.91 {
                self.log_post("the-pick")?;
                plucked = true;
            }
            let stride =
                post.at(Vec3::ZERO) - IVec3::from_array(post.feet).as_vec3() - vec3(0.5, 0., 0.5);
            if post.sling == Sling::Full && post.moving() && stride.length() > 0.12 {
                break;
            }
            if i == 12 {
                self.log_post("outbound")?;
                self.c.physical_key(KeyA, true);
            }
            if i == 18 {
                self.c.physical_key(KeyW, true);
            }
            if i == 33 {
                self.c.physical_key(KeyW, false);
            }
            if i == 45 {
                self.c.physical_key(KeyA, false);
                self.turn(pivot, 10)?;
            }
            self.tick()?;
        }
        ensure!(
            vaulted
                && plucked
                && self.purl()?.sling == Sling::Full
                && self.c.g.world.get(crop) == Seedling
                && self.c.g.pack.count(Berry) == 1,
            "Physical harvest failed {:?}",
            self.purl()?
        );
        self.log_post("a-full-sling")?;
        self.leaf_save("cargo-saved")?;
        self.rest(6)?;
        self.log_post("return-route-resumed")?;
        self.rest(12)?;
        self.greet(13)?;
        self.rest(29)?;
        self.greet(22)?;
        self.rest(19)?;
        self.log_post("incoming-mail")?;
        ensure!(
            self.c.g.offer() == Some(Offer::Take),
            "No handoff at {:?} {:?}",
            self.purl()?,
            self.c.g.offer()
        );
        self.tap(KeyP)?;
        self.rest(34)?;
        self.log_post("unpacked")?;
        ensure!(self.c.g.pack.count(Berry) == 4 && self.purl()?.sling == Sling::Woven);
        self.post_whistle()?;
        self.rest(23)?;
        self.log_post("wait-here")?;
        self.leaf_save("empty-sling-saved")?;
        self.rest(19)?;
        self.log_post("purl-still-waiting")?;
        // Back around the north end. The second branch was sown on
        // camera and has ripened while we were on the other side.
        self.walk(-3.18, -2.61)?;
        self.walk(-0.2, -2.68)?;
        self.walk(3.9, 1.1)?;
        self.turn(focus_box(second, Bush).0, 23)?;
        self.rest(17)?;
        ensure!(
            self.c.g.world.get(second) == Bush && self.c.g.offer() == Some(Offer::Send(second)),
            "Second branch: {:?} {:?} {:?}",
            self.c.g.world.get(second),
            self.c.g.offer(),
            self.c.g.focus
        );
        self.log_post("a-garden-of-our-own")?;
        self.tap(KeyP)?;
        let mut picked = false;
        let mut packed = false;
        let mut sighted = false;
        for i in 0..195 {
            let post = self.purl()?;
            if !sighted && matches!(post.order, Order::Gather { reached: 1.., .. }) {
                let partner = post.at(Vec3::ZERO) + Vec3::Y * 0.32;
                self.turn(partner.lerp(focus_box(second, Bush).0, 0.42), 7)?;
                self.c.physical_key(KeyC, true);
                sighted = true;
            }
            if !picked && post.pluck() > 0.93 {
                self.log_post("orchard-close-up")?;
                picked = true;
            }
            if !packed && matches!(post.order, Order::Stow { tick: 28.., .. }) {
                self.log_post("three-fruit-in-flight")?;
                packed = true;
            }
            if matches!(post.order, Order::Heel) {
                break;
            }
            if i == 29 {
                self.log_post("across-the-steps")?;
            }
            self.tick()?;
        }
        self.c.physical_key(KeyC, false);
        ensure!(
            sighted
                && picked
                && packed
                && self.purl()?.sling == Sling::Full
                && self.c.g.world.get(second) == Seedling
                && self.c.g.pack.count(Berry) == 4,
            "Second harvest failed: {:?}",
            self.purl()?
        );
        self.rest(22)?;
        self.greet(14)?;
        self.rest(15)?;
        self.log_post("the-last-three")?;
        ensure!(
            self.c.g.offer() == Some(Offer::Take),
            "Second arrival: {:?} {:?}",
            self.c.g.offer(),
            self.purl()?
        );
        self.tap(KeyP)?;
        self.rest(20)?;
        self.log_post("seven-in-the-kit")?;
        self.walk(0.5, 3.8)?;
        self.rest(18)?;
        self.greet(20)?;
        self.rest(28)?;
        self.log_post("walking-home")?;
        self.tap(F5)?;
        self.rest(28)?;
        ensure!(
            self.c.g.pack.count(Berry) == 7
                && self.purl()?.sling == Sling::Woven
                && self.purl()?.order == Order::Heel
        );
        self.note("Three fruit, one gift, one sown; two braids woven, two returning harvests of three. Seven in the kit.");
        Ok(())
    }
}
