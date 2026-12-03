//! Item stacks on the wire (brain/wire/wire-slots.md): a count, an item id, then a data-component
//! patch. A component this layer cannot step over ends what can be read of the frame, as
//! clojurecraft's `read-slot` does; which one is kept, so coverage can name the next to read.
//! The tool's wear (`damage`, `max_damage`) is kept, not stepped over (issue 16e: a pickaxe
//! wearing out was invisible to the planner, blaze wall 7).

use data::generated::registries::DATA_COMPONENT_TYPE;

use crate::ParseError;
use crate::bytes::Reader;

/// One slot.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Empty,
    /// An item and how many (always at least 1), with its wear when the server sent it.
    Item {
        item: u32,
        count: i32,
        #[serde(default)]
        wear: Wear,
    },
    /// An item whose components could not all be read: the item and count are right, the wear
    /// is what was read before `stopped_at` (the component id with no reader), and the rest of
    /// the frame is unreadable after it.
    Truncated {
        item: u32,
        count: i32,
        #[serde(default)]
        wear: Wear,
        #[serde(default)]
        stopped_at: Option<i32>,
    },
    /// An item whose `potion_contents` names a potion and carries no custom effects (issue 85:
    /// a water bottle, an awkward potion and a fire resistance potion are one item kind, told
    /// apart only by this): the item, how many, and the potion's id in the `minecraft:potion`
    /// registry (`data::generated::registries::POTION`).
    Potion {
        item: u32,
        count: i32,
        potion: u32,
    },
}

/// A stack's wear as its components say: `damage` used of `max_damage` (an absent component is
/// the item's default: no damage, the generated `item_props::max_damage`).
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wear {
    pub damage: Option<i32>,
    pub max_damage: Option<i32>,
}

impl Slot {
    /// An item with no components, as most stacks are.
    pub fn item(item: u32, count: i32) -> Self {
        Slot::Item {
            item,
            count,
            wear: Wear::default(),
        }
    }

    /// The item and count, if the slot holds anything.
    pub fn stack(self) -> Option<(u32, i32)> {
        match self {
            Slot::Empty => None,
            Slot::Item { item, count, .. }
            | Slot::Truncated { item, count, .. }
            | Slot::Potion { item, count, .. } => Some((item, count)),
        }
    }

    /// The potion the stack's `potion_contents` names, if it names one (issue 85).
    pub fn potion(self) -> Option<u32> {
        match self {
            Slot::Potion { potion, .. } => Some(potion),
            Slot::Empty | Slot::Item { .. } | Slot::Truncated { .. } => None,
        }
    }

    /// The stack's wear, if the slot holds anything.
    pub fn wear(self) -> Option<Wear> {
        match self {
            Slot::Empty => None,
            Slot::Item { wear, .. } | Slot::Truncated { wear, .. } => Some(wear),
            Slot::Potion { .. } => Some(Wear::default()),
        }
    }

    pub fn truncated(self) -> bool {
        matches!(self, Slot::Truncated { .. })
    }

    /// The component that cut the slot short, by name.
    pub fn stopped_at(self) -> Option<&'static str> {
        match self {
            Slot::Truncated {
                stopped_at: Some(id),
                ..
            } => Some(component_name(id)),
            Slot::Truncated { .. } | Slot::Empty | Slot::Item { .. } | Slot::Potion { .. } => None,
        }
    }
}

/// A component id's name (`unknown` when the generated table lacks it).
pub fn component_name(id: i32) -> &'static str {
    usize::try_from(id)
        .ok()
        .and_then(|i| DATA_COMPONENT_TYPE.get(i))
        .copied()
        .unwrap_or("unknown")
}

/// How a data component the bot can step over is written: a varint, or nothing (a unit). These
/// are clojurecraft's `component-codecs`, read from the game's `DataComponents` stream codecs.
/// `potion_contents` (issue 77) is `PotionContents.STREAM_CODEC` from the 26.1.2 jar (javap,
/// probe 46151140850): a composite of an optional potion (`Potion.STREAM_CODEC`, a registry id
/// as a varint), an optional custom colour (`ByteBufCodecs.INT`, four bytes), the custom
/// effects (`MobEffectInstance.STREAM_CODEC` as a list) and an optional custom name
/// (`STRING_UTF8`). A witch's potion (race 46140744043) carries no custom effects.
///
/// `enchantments` and `stored_enchantments` are `ItemEnchantments.STREAM_CODEC` (javap, probe
/// 47064389191): a composite of one `ByteBufCodecs.map` from `Enchantment.STREAM_CODEC`
/// (`holderRegistry(ENCHANTMENT)`, a registry id as a varint) to a `VAR_INT` level, the map's
/// size a varint first; no tooltip flag. `dyed_color` is `DyedItemColor.STREAM_CODEC`, one
/// `ByteBufCodecs.INT`. A ruined portal's chest window was cut at slot 18 (race 47059134752,
/// "window 1, -17 slots ... shows nothing"; issue 84 wall 10): its loot's golden gear is
/// enchanted at random.
enum Codec {
    VarInt,
    Int,
    Unit,
    PotionContents,
    Enchantments,
}

fn codec(component_id: i32) -> Option<Codec> {
    match component_name(component_id) {
        "max_stack_size" | "max_damage" | "damage" | "repair_cost" => Some(Codec::VarInt),
        "dyed_color" => Some(Codec::Int),
        "unbreakable" => Some(Codec::Unit),
        "potion_contents" => Some(Codec::PotionContents),
        "enchantments" | "stored_enchantments" => Some(Codec::Enchantments),
        _ => None,
    }
}

/// Steps over an `ItemEnchantments` value: its size, then each enchantment's registry id and
/// level, all varints.
fn skip_enchantments(r: &mut Reader<'_>) -> Result<(), ParseError> {
    let n = r.length()?;
    for _ in 0..n {
        r.varint()?;
        r.varint()?;
    }
    Ok(())
}

/// Reads a `potion_contents` value: `Err(())` inside `Ok` when it holds custom effects, else
/// the potion it names (issue 85 keeps it: the bot brews and drinks by it). A
/// `MobEffectInstance` is its effect then its `Details` (a recursive record whose stream codec
/// the jar read here has not shown), so a list that is not empty is left unread: the slot ends
/// as `Truncated` there, counted, never guessed.
fn read_potion_contents(r: &mut Reader<'_>) -> Result<Result<Option<u32>, ()>, ParseError> {
    let potion = if r.bool()? {
        u32::try_from(r.varint()?).ok()
    } else {
        None
    };
    if r.bool()? {
        r.i32()?;
    }
    if r.varint()? != 0 {
        return Ok(Err(()));
    }
    if r.bool()? {
        r.string()?;
    }
    Ok(Ok(potion))
}

/// A slot: count (≤ 0 is empty), item, then the component patch (added count, removed count,
/// each added type with its value, each removed type).
pub fn read_slot(r: &mut Reader<'_>) -> Result<Slot, ParseError> {
    let count = r.varint()?;
    if count <= 0 {
        return Ok(Slot::Empty);
    }
    let item = r.varint()? as u32;
    let added = r.length()?;
    let removed = r.length()?;
    let mut wear = Wear::default();
    let mut potion = None;
    for _ in 0..added {
        let id = r.varint()?;
        match codec(id) {
            Some(Codec::VarInt) => {
                let v = r.varint()?;
                match component_name(id) {
                    "damage" => wear.damage = Some(v),
                    "max_damage" => wear.max_damage = Some(v),
                    _ => {}
                }
            }
            Some(Codec::Unit) => {}
            Some(Codec::Int) => {
                r.i32()?;
            }
            Some(Codec::Enchantments) => skip_enchantments(r)?,
            Some(Codec::PotionContents) => {
                let Ok(p) = read_potion_contents(r)? else {
                    return Ok(Slot::Truncated {
                        item,
                        count,
                        wear,
                        stopped_at: Some(id),
                    });
                };
                potion = p;
            }
            None => {
                return Ok(Slot::Truncated {
                    item,
                    count,
                    wear,
                    stopped_at: Some(id),
                });
            }
        }
    }
    for _ in 0..removed {
        r.varint()?;
    }
    // A potion's stack wears nothing; one that names a potion keeps it (issue 85).
    if let Some(potion) = potion
        && wear == Wear::default()
    {
        return Ok(Slot::Potion {
            item,
            count,
            potion,
        });
    }
    Ok(Slot::Item { item, count, wear })
}

/// A slot as a server writes it, for the server model: count, item, and a component patch of
/// its wear when it has any (the inverse of `read_slot` for the stacks the model makes).
pub fn write_slot(w: &mut crate::bytes::Writer, s: Slot) {
    match s.stack() {
        None => w.varint(0),
        Some((item, count)) => {
            w.varint(count);
            w.varint(item as i32);
            let wear = s.wear().unwrap_or_default();
            let added: Vec<(&str, i32)> =
                [("damage", wear.damage), ("max_damage", wear.max_damage)]
                    .into_iter()
                    .filter_map(|(n, v)| Some((n, v?)))
                    .collect();
            let potion = s.potion();
            w.varint(i32::try_from(added.len()).unwrap_or(0) + i32::from(potion.is_some()));
            w.varint(0);
            for (name, v) in added {
                w.varint(component_id(name).unwrap_or(-1));
                w.varint(v);
            }
            // `potion_contents`: the potion, no colour, no custom effects, no name.
            if let Some(p) = potion {
                w.varint(component_id("potion_contents").unwrap_or(-1));
                w.bool(true);
                w.varint(i32::try_from(p).unwrap_or(0));
                w.bool(false);
                w.varint(0);
                w.bool(false);
            }
        }
    }
}

/// A component's id by name, from the generated table.
pub fn component_id(name: &str) -> Option<i32> {
    DATA_COMPONENT_TYPE
        .iter()
        .position(|n| *n == name)
        .and_then(|i| i32::try_from(i).ok())
}

/// A slot as a client writes it in a click (a "hashed" slot): present, item, count, no
/// component hashes. The bot always sends it empty: it predicts nothing
/// (brain/wire/wire-container-click.md).
pub fn write_hashed_slot(w: &mut crate::bytes::Writer, s: Slot) {
    match s.stack() {
        None => w.bool(false),
        Some((item, count)) => {
            w.bool(true);
            w.varint(item as i32);
            w.varint(count);
            w.varint(0);
            w.varint(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::Writer;

    fn component(name: &str) -> i32 {
        component_id(name).unwrap()
    }

    /// Blaze wall 7: a stone pickaxe's damage is kept, not stepped over.
    #[test]
    fn a_worn_tool_reads_whole_and_keeps_its_wear() {
        let mut w = Writer::new();
        w.varint(1);
        w.varint(820);
        w.varint(1);
        w.varint(0);
        w.varint(component("damage"));
        w.varint(17);
        w.u8(0xAB);
        let mut r = Reader::new(&w.buf);
        assert_eq!(
            read_slot(&mut r),
            Ok(Slot::Item {
                item: 820,
                count: 1,
                wear: Wear {
                    damage: Some(17),
                    max_damage: None
                },
            })
        );
        assert_eq!(r.u8(), Ok(0xAB));
    }

    #[test]
    fn an_unknown_component_truncates_and_is_named() {
        let mut w = Writer::new();
        w.varint(3);
        w.varint(5);
        w.varint(1);
        w.varint(0);
        w.varint(component("custom_name"));
        let mut r = Reader::new(&w.buf);
        let s = read_slot(&mut r).unwrap();
        assert_eq!(
            s,
            Slot::Truncated {
                item: 5,
                count: 3,
                wear: Wear::default(),
                stopped_at: Some(component("custom_name")),
            }
        );
        assert_eq!(s.stopped_at(), Some("custom_name"));
    }

    /// Race 46140744043 lane 2 (rs-l02-b13), a witch's held potion in `set_equipment` (0x66),
    /// as the cuts probe 46150486488 printed it: entity 983, slot 0, then this stack. Its
    /// `potion_contents` (component 51) holds potion 13, no colour, no effects, no name.
    #[test]
    fn a_witchs_potion_reads_whole() {
        let packet: [u8; 14] = [
            0xd7, 0x07, 0x00, 0x01, 0xe2, 0x08, 0x01, 0x00, 0x33, 0x01, 0x0d, 0x00, 0x00, 0x00,
        ];
        assert_eq!(component_name(0x33), "potion_contents");
        let mut r = Reader::new(&packet);
        assert_eq!(r.varint(), Ok(983));
        assert_eq!(r.u8(), Ok(0));
        // Issue 85: the potion it names is kept.
        assert_eq!(
            read_slot(&mut r),
            Ok(Slot::Potion {
                item: 1122,
                count: 1,
                potion: 13
            })
        );
        assert_eq!(r.remaining(), 0, "the stack read to the packet's end");
    }

    /// Race 46124595679 lane 0 (rs-l00-b11, cuts probe 46152583531): a tipped arrow put in the
    /// inventory (`container_set_slot`: window 0, state id 9, slot 40). Its potion_contents
    /// (potion 28) had cut the slot and every slot after it in a window's content.
    #[test]
    fn a_tipped_arrow_in_a_window_slot_reads_whole() {
        let packet: [u8; 15] = [
            0x00, 0x09, 0x00, 0x28, 0x01, 0x8e, 0x0a, 0x01, 0x00, 0x33, 0x01, 0x1c, 0x00, 0x00,
            0x00,
        ];
        let mut r = Reader::new(&packet);
        assert_eq!((r.varint(), r.varint(), r.i16()), (Ok(0), Ok(9), Ok(40)));
        assert_eq!(
            read_slot(&mut r),
            Ok(Slot::Potion {
                item: 1294,
                count: 1,
                potion: 28
            })
        );
        assert_eq!(r.remaining(), 0);
    }

    /// A colour and a name are stepped over; custom effects stop the slot, counted.
    #[test]
    fn potion_contents_steps_its_colour_and_name_and_stops_at_effects() {
        let potion = |effects: i32| {
            let mut w = Writer::new();
            w.varint(1);
            w.varint(1122);
            w.varint(1);
            w.varint(0);
            w.varint(component("potion_contents"));
            w.bool(false);
            w.bool(true);
            w.i32(0x00ff_0000);
            w.varint(effects);
            if effects == 0 {
                w.bool(true);
                w.string("Splash").unwrap();
            }
            w.u8(0xAB);
            w.buf
        };
        let whole = potion(0);
        let mut r = Reader::new(&whole);
        assert_eq!(read_slot(&mut r), Ok(Slot::item(1122, 1)));
        assert_eq!(r.u8(), Ok(0xAB));
        let effects = potion(1);
        let s = read_slot(&mut Reader::new(&effects)).unwrap();
        assert!(s.truncated());
        assert_eq!(s.stopped_at(), Some("potion_contents"));
    }

    #[test]
    fn a_written_worn_slot_reads_back() {
        let s = Slot::Item {
            item: 820,
            count: 1,
            wear: Wear {
                damage: Some(40),
                max_damage: Some(131),
            },
        };
        let mut w = Writer::new();
        write_slot(&mut w, s);
        assert_eq!(read_slot(&mut Reader::new(&w.buf)), Ok(s));
        let plain = Slot::item(7, 64);
        let mut w = Writer::new();
        write_slot(&mut w, plain);
        assert_eq!(read_slot(&mut Reader::new(&w.buf)), Ok(plain));
    }

    /// Issue 85: a potion written by the server model reads back with its potion, and a
    /// `potion_contents` naming none (a stack with only a colour) is a plain item.
    #[test]
    fn a_written_potion_reads_back_with_its_potion() {
        let s = Slot::Potion {
            item: 1122,
            count: 3,
            potion: 4,
        };
        assert_eq!(s.potion(), Some(4));
        assert_eq!(s.stack(), Some((1122, 3)));
        let mut w = Writer::new();
        write_slot(&mut w, s);
        assert_eq!(read_slot(&mut Reader::new(&w.buf)), Ok(s));
        assert_eq!(Slot::item(1122, 1).potion(), None);
    }

    /// Issue 84 wall 10: a ruined portal's chest window was cut at an enchanted golden tool. Its
    /// `enchantments` (a varint-counted map of registry id to level) and its wear read whole, a
    /// dyed leather piece's colour too, and the next stack after them is read.
    #[test]
    fn enchanted_and_dyed_stacks_read_whole() {
        let mut w = Writer::new();
        w.varint(1);
        w.varint(880);
        w.varint(2);
        w.varint(0);
        w.varint(component("damage"));
        w.varint(9);
        w.varint(component("enchantments"));
        w.varint(2);
        w.varint(12);
        w.varint(1);
        w.varint(36);
        w.varint(3);
        w.varint(1);
        w.varint(900);
        w.varint(1);
        w.varint(0);
        w.varint(component("dyed_color"));
        w.i32(0x00a0_6540);
        w.varint(1);
        w.varint(1010);
        w.varint(1);
        w.varint(0);
        w.varint(component("stored_enchantments"));
        w.varint(1);
        w.varint(5);
        w.varint(2);
        w.u8(0xAB);
        let mut r = Reader::new(&w.buf);
        assert_eq!(
            read_slot(&mut r),
            Ok(Slot::Item {
                item: 880,
                count: 1,
                wear: Wear {
                    damage: Some(9),
                    max_damage: None
                },
            })
        );
        assert_eq!(read_slot(&mut r), Ok(Slot::item(900, 1)));
        assert_eq!(read_slot(&mut r), Ok(Slot::item(1010, 1)));
        assert_eq!(r.u8(), Ok(0xAB));
    }

    /// Race 47059134752 lane 0 (rs-l00-b01, cuts probe 47066619013): the ruined portal's chest
    /// window as the server sent it (window 1, state id 1, 63 slots), cut before at slot 18's
    /// enchanted golden shovel. The probe printed the packet's first bytes only: the chest's own
    /// 27 slots read whole, 13 stacks, three of them enchanted gold.
    #[test]
    fn a_ruined_portals_chest_window_reads_whole() {
        let hex = "01013f00000001c309000000059a0a00000000059a0a00000000019a0a0000000008df08000000019a0a000001df08000001a00701000d01290101c309000001fc06000000019f0701000d012305000001e80a000001a30701000d010804000000000000000000000000000000";
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .filter_map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
            .collect();
        let mut r = Reader::new(&bytes);
        assert_eq!((r.varint(), r.varint()), (Ok(1), Ok(1)));
        let n = r.length().unwrap();
        assert_eq!(n, 63);
        let chest: Vec<Slot> = (0..27).map(|_| read_slot(&mut r).unwrap()).collect();
        assert!(chest.iter().all(|s| !s.truncated()), "{chest:?}");
        assert_eq!(chest.iter().filter(|s| s.stack().is_some()).count(), 13);
        assert_eq!(chest[18].stack(), Some((928, 1)), "the golden shovel");
    }

    #[test]
    fn zero_or_negative_counts_are_empty() {
        for n in [0, -4] {
            let mut w = Writer::new();
            w.varint(n);
            assert_eq!(read_slot(&mut Reader::new(&w.buf)), Ok(Slot::Empty));
        }
    }
}
