//! Which healing potion one of the party in danger drinks, and out of whose pack: its own best, unless another's gives twice as much and none of it would run over. A potion sent across
//! costs nobody's action, as a player sends one.
//!
//! (On the High Hall's stair the Dark Urge stood at five hit points of two hundred and drank the small potion of its own, worth seven; two of the greatest, worth forty-five each, lay in
//! Karlach's pack, who had hardly a scratch, and the next blow laid it down, 2026-12-24.)

use serde_json::{json, Value};

use super::super::tactics::{self, Bonus, LENT, POTIONS};
use super::super::Turn;
use crate::bridge::osi::same;
use crate::bridge::BridgeError;
use crate::play::{story, Player};

/// What each of [`POTIONS`] gives back, on the average of its dice.
const GIVES: [i64; POTIONS.len()] = [45, 28, 14, 7];
/// The share of its life the holder of a single healing potion has at the least to hand that one over.
const LENDS: f64 = 0.5;

/// One stack of healing potions in another's pack.
#[derive(Debug, Clone, PartialEq)]
struct Stack {
    /// whose pack it is in, by its place in the party
    giver: usize,
    /// which of [`POTIONS`] it is
    kind: usize,
    /// how many there are
    amount: i64,
}

/// The stack one is handed from: the best kind that does not run over what is `missing` (the smallest there is, where all do), out of the pack that holds the most potions; the last of a
/// pack only where its holder is `hale`.
fn lent<'a>(stacks: &'a [Stack], hale: &[bool], missing: i64) -> Option<&'a Stack> {
    let total = |giver: usize| stacks.iter().filter(|s| s.giver == giver).map(|s| s.amount).sum::<i64>();
    let spared: Vec<&Stack> = stacks.iter().filter(|s| total(s.giver) >= 2 || hale.get(s.giver) == Some(&true)).collect();
    let fits = |s: &&&Stack| GIVES[s.kind] <= missing;
    let best = spared.iter().filter(fits).min_by_key(|s| (s.kind, -total(s.giver)));
    best.or_else(|| spared.iter().max_by_key(|s| (s.kind, total(s.giver)))).copied()
}

/// The healing potion `who`, in danger, drinks with its bonus action, or is handed first (once a turn): see the module's notes.
pub(in crate::play::combat) fn draught(player: &mut Player, who: &str, t: &Turn) -> Result<Option<Bonus>, BridgeError> {
    let asked: Vec<(&str, &str)> = POTIONS.iter().map(|p| (*p, who)).collect();
    let own = player.bridge.items_in_inventories(&asked)?.into_iter().enumerate().find_map(|(kind, item)| item.map(|item| (kind, item)));
    if !t.used.iter().any(|u| u == LENT) {
        let missing = player.bridge.max_hitpoints(who)?.unwrap_or(0) - player.bridge.hitpoints(who)?.unwrap_or(0);
        let better = |kind: usize| own.as_ref().is_none_or(|(mine, _)| GIVES[kind] >= 2 * GIVES[*mine] && GIVES[kind] <= missing);
        let others: Vec<String> = story::party(player)?.into_iter().filter(|m| !same(m, who)).collect();
        let asked: Vec<(&str, &str)> = others.iter().flat_map(|m| POTIONS.iter().map(move |p| (*p, m.as_str()))).collect();
        let (mut stacks, mut items) = (Vec::new(), Vec::new());
        for (i, item) in player.bridge.items_in_inventories(&asked)?.into_iter().enumerate() {
            let Some(item) = item else { continue };
            let amount = player.bridge.query("GetStackAmount", &[json!(item), Value::Null, Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(1);
            stacks.push(Stack { giver: i / POTIONS.len(), kind: i % POTIONS.len(), amount });
            items.push(item);
        }
        let hale = others.iter().map(|m| Ok(tactics::health(player, m)?.is_none_or(|share| share > LENDS))).collect::<Result<Vec<bool>, BridgeError>>()?;
        if let Some(stack) = lent(&stacks, &hale, missing).filter(|s| better(s.kind)) {
            if let Some(item) = stacks.iter().position(|s| s == stack).and_then(|at| items.get(at)) {
                return Ok(Some(Bonus::Hand(item.clone(), others[stack.giver].clone())));
            }
        }
    }
    Ok(own.map(|(_, item)| Bonus::Drink(item)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// So many of a kind in the pack of the `giver`th.
    fn stack(giver: usize, kind: usize, amount: i64) -> Stack {
        Stack { giver, kind, amount }
    }

    #[test]
    fn the_strongest_that_does_not_run_over_is_sent_across() {
        let stacks = [stack(0, 3, 1), stack(1, 0, 2), stack(1, 1, 1), stack(2, 1, 1)];
        assert_eq!(lent(&stacks, &[true; 3], 200), Some(&stacks[1]), "Karlach's greatest, for one at death's door");
        assert_eq!(lent(&stacks, &[true; 3], 30), Some(&stacks[2]), "a superior one for thirty lost, out of the fuller pack");
        assert_eq!(lent(&stacks, &[true; 3], 5), Some(&stacks[0]), "the smallest where all run over");
    }

    #[test]
    fn a_hurt_holder_keeps_its_last() {
        let stacks = [stack(0, 0, 1), stack(1, 3, 2)];
        assert_eq!(lent(&stacks, &[false, false], 200), Some(&stacks[1]));
        assert_eq!(lent(&stacks[..1], &[false, false], 200), None);
        assert_eq!(lent(&stacks, &[true, false], 200), Some(&stacks[0]));
    }
}
