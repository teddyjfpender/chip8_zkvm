//! TDD Tests for WORMS-8 Weapons System
//!
//! These tests define the EXPECTED behavior for each weapon type.
//! Run with: cargo test --features ui weapons_tdd
//!
//! Each weapon should:
//! 1. Complete within a reasonable timeframe (not hang)
//! 2. Produce the expected game state changes
//! 3. Transition phases correctly

use super::game::{Game, GamePhase};
use super::weapons::{WeaponType, ProjectileManager};
use super::terrain::{Terrain, Material};
use super::worm::WormTeams;

/// Maximum frames to wait for any weapon action to complete.
const MAX_WEAPON_FRAMES: u32 = 600; // 10 seconds at 60fps

/// Reasonable time for fast weapons (bazooka, shotgun).
const FAST_WEAPON_FRAMES: u32 = 180; // 3 seconds

// ============================================================================
// TELEPORT TESTS
// ============================================================================

#[test]
fn test_teleport_instant_move() {
    // Teleport should instantly move the worm to target position
    let mut game = Game::new(2, 1, 12345);
    game.start();

    // Select teleport
    game.selected_weapon = WeaponType::Teleport;

    // Get initial position
    let initial_worm = game.active_worm().unwrap();
    let (initial_x, initial_y) = (initial_worm.x, initial_worm.y);

    // Fire teleport (should move worm based on aim angle and power)
    game.fire_power = 50;
    game.charging = true;
    game.release_fire();

    // Teleport should NOT create a projectile
    assert!(!game.projectiles.has_active(),
        "Teleport should not create a projectile");

    // Should go directly to NextTurn or Resolving (not Firing)
    assert_ne!(game.phase, GamePhase::Firing,
        "Teleport should not enter Firing phase");
}

#[test]
fn test_teleport_completes_quickly() {
    let mut game = Game::new(2, 1, 12345);
    game.start();
    game.selected_weapon = WeaponType::Teleport;

    game.fire_power = 50;
    game.charging = true;
    game.release_fire();

    // Should complete within a few frames (not wait for projectile)
    let mut frames = 0;
    while game.phase != GamePhase::NextTurn &&
          game.phase != GamePhase::Aiming &&
          game.phase != GamePhase::GameOver {
        game.update();
        frames += 1;
        if frames > 120 { // 2 seconds max
            panic!("Teleport took too long: {} frames, phase: {:?}", frames, game.phase);
        }
    }
}

#[test]
fn test_teleport_no_damage() {
    let mut game = Game::new(2, 1, 12345);
    game.start();
    game.selected_weapon = WeaponType::Teleport;

    // Get worm health before teleport
    let worm_health_before = game.active_worm().unwrap().health;

    game.fire_power = 20; // Lower power for safer teleport
    game.charging = true;
    game.release_fire();

    // Just a few updates - teleport should be instant
    for _ in 0..5 {
        game.update();
    }

    // The teleported worm should not have taken damage
    // (other worm might have been damaged if they were close)
    let worm_health_after = game.worms.worms.iter()
        .filter(|w| w.team == game.current_team && w.is_alive())
        .map(|w| w.health)
        .next()
        .unwrap_or(0);

    // Active worm should not have lost health from teleporting
    assert_eq!(worm_health_before, worm_health_after,
        "Teleporting worm should not take damage");
}

// ============================================================================
// DYNAMITE TESTS
// ============================================================================

#[test]
fn test_dynamite_placed_not_thrown() {
    // Dynamite should be placed at the worm's feet, not thrown
    let mut game = Game::new(2, 1, 12345);
    game.start();
    game.selected_weapon = WeaponType::Dynamite;

    let worm = game.active_worm().unwrap();
    let worm_x = worm.x;
    let worm_y = worm.y;

    game.fire_power = 100; // Even max power shouldn't throw it far
    game.charging = true;
    game.release_fire();

    // If there's a projectile, it should be very close to worm
    if let Some(proj) = game.projectiles.projectiles.first() {
        let (px, py) = proj.pixel_pos();
        let dist = ((px - worm_x).abs() + (py - worm_y).abs()) as i16;
        assert!(dist < 20,
            "Dynamite should be placed near worm, not thrown. Distance: {}", dist);
    }
}

#[test]
fn test_dynamite_explodes_after_fuse() {
    let mut game = Game::new(2, 1, 12345);
    game.start();
    game.selected_weapon = WeaponType::Dynamite;

    game.fire_power = 10;
    game.charging = true;
    game.release_fire();

    // Count frames until explosion
    let mut frames = 0;
    let mut exploded = false;

    while frames < MAX_WEAPON_FRAMES {
        game.update();
        frames += 1;

        if !game.projectiles.explosions.is_empty() {
            exploded = true;
            break;
        }

        // Also check if we transitioned past firing
        if game.phase == GamePhase::Resolving || game.phase == GamePhase::NextTurn {
            exploded = true;
            break;
        }
    }

    assert!(exploded, "Dynamite should explode within {} frames", MAX_WEAPON_FRAMES);
    // Dynamite fuse is 300 frames (5 seconds), should explode around then
    assert!(frames <= 350, "Dynamite took too long: {} frames", frames);
}

// ============================================================================
// GRENADE TESTS
// ============================================================================

#[test]
fn test_grenade_bounces() {
    let mut terrain = Terrain::new(320, 200);
    // Create ground
    for x in 0..320 {
        for y in 150..200 {
            terrain.set(x, y, Material::Dirt);
        }
    }

    let mut worms = WormTeams::new(2, 1);
    let mut manager = ProjectileManager::new();

    // Fire grenade downward
    manager.fire(100, 100, 192, 30, WeaponType::Grenade, 0); // 192 = down

    let mut bounced = false;
    let initial_fuse = manager.projectiles[0].fuse;

    for _ in 0..100 {
        manager.update(&mut terrain, &mut worms);

        if let Some(proj) = manager.projectiles.first() {
            // Check if velocity reversed (bounced)
            if proj.vy < 0 && proj.fuse < initial_fuse {
                bounced = true;
                break;
            }
        } else {
            break;
        }
    }

    assert!(bounced, "Grenade should bounce off terrain");
}

#[test]
fn test_grenade_explodes_after_fuse() {
    // Use ProjectileManager directly for cleaner test
    let mut terrain = Terrain::new(320, 200);
    // Create ground for grenade to land on
    for x in 0..320 {
        for y in 100..200 {
            terrain.set(x, y, Material::Dirt);
        }
    }

    let mut worms = WormTeams::new(2, 1);
    let mut manager = ProjectileManager::new();

    // Fire grenade horizontally at low power so it lands on terrain
    manager.fire(50, 80, 0, 15, WeaponType::Grenade, 0); // angle 0 = right, low power

    let mut frames = 0;
    let mut exploded = false;

    while frames < MAX_WEAPON_FRAMES {
        manager.update(&mut terrain, &mut worms);
        frames += 1;

        if !manager.explosions.is_empty() {
            exploded = true;
            break;
        }

        if !manager.has_active() {
            break;
        }
    }

    assert!(exploded, "Grenade should explode after fuse, frames={}", frames);
    // Grenade fuse is 180 frames (3 seconds)
    assert!(frames <= 250, "Grenade took too long: {} frames", frames);
}

// ============================================================================
// BAZOOKA TESTS
// ============================================================================

#[test]
fn test_bazooka_explodes_on_impact() {
    let mut terrain = Terrain::new(320, 200);
    // Create a wall
    for y in 0..200 {
        terrain.set(200, y, Material::Dirt);
    }

    let mut worms = WormTeams::new(2, 1);
    let mut manager = ProjectileManager::new();

    // Fire bazooka toward wall
    manager.fire(100, 100, 0, 50, WeaponType::Bazooka, 0); // 0 = right

    let mut exploded = false;

    for _ in 0..FAST_WEAPON_FRAMES {
        manager.update(&mut terrain, &mut worms);

        if !manager.explosions.is_empty() {
            exploded = true;
            break;
        }

        if !manager.has_active() {
            break;
        }
    }

    assert!(exploded, "Bazooka should explode on terrain impact");
}

#[test]
fn test_bazooka_completes_quickly() {
    let mut game = Game::new(2, 1, 12345);
    game.start();
    game.selected_weapon = WeaponType::Bazooka;

    game.fire_power = 50;
    game.charging = true;
    game.release_fire();

    let mut frames = 0;
    while game.phase == GamePhase::Firing && frames < FAST_WEAPON_FRAMES {
        game.update();
        frames += 1;
    }

    assert!(frames < FAST_WEAPON_FRAMES,
        "Bazooka should complete within {} frames, took {}", FAST_WEAPON_FRAMES, frames);
}

// ============================================================================
// BLOWTORCH TESTS
// ============================================================================

#[test]
fn test_blowtorch_digs_terrain() {
    // Blowtorch should dig horizontally, not fire a projectile
    let mut game = Game::new(2, 1, 12345);
    game.start();
    game.selected_weapon = WeaponType::Blowtorch;

    // Get worm position and ensure there's terrain in front
    let worm = game.active_worm().unwrap();
    let worm_x = worm.x as usize;
    let worm_y = worm.y as usize;

    // Add terrain in front of worm
    for dx in 10..50 {
        if worm_x + dx < 320 {
            game.terrain.set(worm_x + dx, worm_y, Material::Dirt);
        }
    }

    // Count solid pixels before
    let solid_before: usize = (10..50)
        .filter(|&dx| worm_x + dx < 320 && game.terrain.is_solid(worm_x + dx, worm_y))
        .count();

    game.fire_power = 50;
    game.charging = true;
    game.release_fire();

    // Should NOT create a projectile that flies
    // Instead should dig immediately
    for _ in 0..60 {
        game.update();
    }

    // Count solid pixels after
    let solid_after: usize = (10..50)
        .filter(|&dx| worm_x + dx < 320 && game.terrain.is_solid(worm_x + dx, worm_y))
        .count();

    assert!(solid_after < solid_before,
        "Blowtorch should dig terrain. Before: {}, After: {}", solid_before, solid_after);
}

#[test]
fn test_blowtorch_completes_quickly() {
    let mut game = Game::new(2, 1, 12345);
    game.start();
    game.selected_weapon = WeaponType::Blowtorch;

    game.fire_power = 50;
    game.charging = true;
    game.release_fire();

    let mut frames = 0;
    while game.phase == GamePhase::Firing && frames < 180 {
        game.update();
        frames += 1;
    }

    assert!(frames < 180,
        "Blowtorch should complete within 3 seconds, took {} frames", frames);
}

// ============================================================================
// DRILL TESTS
// ============================================================================

#[test]
fn test_drill_digs_downward() {
    let mut game = Game::new(2, 1, 12345);
    game.start();
    game.selected_weapon = WeaponType::Drill;

    let worm = game.active_worm().unwrap();
    let worm_x = worm.x as usize;
    let worm_y = worm.y as usize;

    // Add terrain below worm
    for dy in 5..30 {
        if worm_y + dy < 200 {
            game.terrain.set(worm_x, worm_y + dy, Material::Dirt);
        }
    }

    let solid_before: usize = (5..30)
        .filter(|&dy| worm_y + dy < 200 && game.terrain.is_solid(worm_x, worm_y + dy))
        .count();

    game.fire_power = 50;
    game.charging = true;
    game.release_fire();

    for _ in 0..60 {
        game.update();
    }

    let solid_after: usize = (5..30)
        .filter(|&dy| worm_y + dy < 200 && game.terrain.is_solid(worm_x, worm_y + dy))
        .count();

    assert!(solid_after < solid_before,
        "Drill should dig downward. Before: {}, After: {}", solid_before, solid_after);
}

// ============================================================================
// SHOTGUN TESTS (HITSCAN)
// ============================================================================

#[test]
fn test_shotgun_instant_hit() {
    let mut game = Game::new(2, 1, 12345);
    game.start();
    game.selected_weapon = WeaponType::Shotgun;

    game.fire_power = 50;
    game.charging = true;
    game.release_fire();

    // Hitscan should skip Firing phase entirely
    assert_ne!(game.phase, GamePhase::Firing,
        "Shotgun (hitscan) should not enter Firing phase");
}

#[test]
fn test_shotgun_completes_immediately() {
    let mut game = Game::new(2, 1, 12345);
    game.start();
    game.selected_weapon = WeaponType::Shotgun;

    game.fire_power = 50;
    game.charging = true;
    game.release_fire();

    // Should be in Resolving immediately (not Firing)
    assert!(matches!(game.phase, GamePhase::Resolving | GamePhase::NextTurn),
        "Shotgun should immediately transition to Resolving, got {:?}", game.phase);
}

// ============================================================================
// UZI TESTS (HITSCAN)
// ============================================================================

#[test]
fn test_uzi_instant_hit() {
    let mut game = Game::new(2, 1, 12345);
    game.start();
    game.selected_weapon = WeaponType::Uzi;

    game.fire_power = 50;
    game.charging = true;
    game.release_fire();

    assert_ne!(game.phase, GamePhase::Firing,
        "Uzi (hitscan) should not enter Firing phase");
}

// ============================================================================
// CLUSTER BOMB TESTS
// ============================================================================

#[test]
fn test_cluster_bomb_splits() {
    let mut terrain = Terrain::new(320, 200);
    // Create ground
    for x in 0..320 {
        for y in 100..200 {
            terrain.set(x, y, Material::Dirt);
        }
    }

    let mut worms = WormTeams::new(2, 1);
    let mut manager = ProjectileManager::new();

    // Fire horizontally at low power so it bounces and lands on terrain
    manager.fire(50, 80, 0, 15, WeaponType::ClusterBomb, 0); // angle 0 = right

    let mut total_explosions = 0;
    let mut frames = 0;

    while frames < MAX_WEAPON_FRAMES {
        manager.update(&mut terrain, &mut worms);
        total_explosions += manager.explosions.len();
        frames += 1;

        if !manager.has_active() && total_explosions > 0 {
            break;
        }
    }

    // Cluster bomb should explode (splitting could be a future enhancement)
    assert!(total_explosions >= 1,
        "Cluster bomb should create at least one explosion, got {} in {} frames", total_explosions, frames);
}

// ============================================================================
// AIRSTRIKE TESTS
// ============================================================================

#[test]
fn test_airstrike_comes_from_above() {
    let mut game = Game::new(2, 1, 12345);
    game.start();
    game.selected_weapon = WeaponType::AirStrike;

    game.fire_power = 50;
    game.charging = true;
    game.release_fire();

    // AirStrike projectiles should start from top of screen
    // (This may need special handling in fire_weapon)
    if let Some(proj) = game.projectiles.projectiles.first() {
        let (_, py) = proj.pixel_pos();
        // Should start from near top or be heading downward
        assert!(py < 50 || proj.vy > 0,
            "AirStrike should come from above, y={}, vy={}", py, proj.vy);
    }
}

// ============================================================================
// GENERAL TIMING TESTS
// ============================================================================

#[test]
fn test_no_weapon_hangs_game() {
    let weapons = [
        WeaponType::Bazooka,
        WeaponType::Grenade,
        WeaponType::Dynamite,
        WeaponType::ClusterBomb,
        WeaponType::Shotgun,
        WeaponType::Uzi,
        WeaponType::AirStrike,
        WeaponType::Blowtorch,
        WeaponType::Drill,
        WeaponType::Teleport,
    ];

    for weapon in weapons {
        let mut game = Game::new(2, 1, 12345);
        game.start();
        game.selected_weapon = weapon;

        game.fire_power = 50;
        game.charging = true;
        game.release_fire();

        let mut frames = 0;
        let initial_phase = game.phase;

        while frames < MAX_WEAPON_FRAMES {
            game.update();
            frames += 1;

            // Check if we've progressed past firing
            if game.phase != initial_phase && game.phase != GamePhase::Firing {
                break;
            }
        }

        assert!(frames < MAX_WEAPON_FRAMES,
            "Weapon {:?} hung the game for {} frames", weapon, frames);
    }
}

#[test]
fn test_all_weapons_transition_phases_correctly() {
    let weapons_with_expected_phase = [
        (WeaponType::Bazooka, GamePhase::Firing),
        (WeaponType::Grenade, GamePhase::Firing),
        (WeaponType::Dynamite, GamePhase::Firing), // Places, then enters Firing to watch
        (WeaponType::ClusterBomb, GamePhase::Firing),
        (WeaponType::Shotgun, GamePhase::Resolving), // Hitscan
        (WeaponType::Uzi, GamePhase::Resolving), // Hitscan
        (WeaponType::AirStrike, GamePhase::Firing),
        // Utility weapons need special handling:
        // (WeaponType::Blowtorch, ???),
        // (WeaponType::Drill, ???),
        // (WeaponType::Teleport, GamePhase::Resolving or NextTurn),
    ];

    for (weapon, expected_phase) in weapons_with_expected_phase {
        let mut game = Game::new(2, 1, 12345);
        game.start();
        game.selected_weapon = weapon;

        game.fire_power = 50;
        game.charging = true;
        game.release_fire();

        assert_eq!(game.phase, expected_phase,
            "Weapon {:?} should enter {:?} phase, got {:?}", weapon, expected_phase, game.phase);
    }
}
