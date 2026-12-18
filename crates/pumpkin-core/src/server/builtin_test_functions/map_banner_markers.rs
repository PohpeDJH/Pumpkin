use std::sync::{Arc, Mutex};

use pumpkin_data::{
    Block,
    data_component::DataComponent,
    data_component_impl::{DataComponentImpl, MapIdImpl},
    item::Item,
    item_stack::ItemStack,
    map_decoration::MapDecorationType,
};
use pumpkin_gametest::{GameTestContext, GameTestError, GameTestResult};
use pumpkin_util::{
    GameMode, Hand, PermissionLvl,
    math::{position::BlockPos, vector3::Vector3},
};

use crate::{server::server_test_manager::server_world, world::map::MapData};

const SUPPORT: BlockPos = BlockPos::new(2, 1, 2);

fn map_with_banner_markers(map: &Arc<Mutex<MapData>>) -> (usize, Vec<(u32, Option<String>)>) {
    let map = map
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    (
        map.banners.len(),
        map.banner_decorations()
            .into_iter()
            .map(|decoration| (decoration.icon_type as u32, decoration.display_name))
            .collect(),
    )
}

pub(super) async fn test_map_banner_markers(test: GameTestContext) -> GameTestResult<()> {
    test.set_dimensions(5, 4, 5).await?;
    test.build_floor(5, 5, &Block::STONE).await?;

    let world = server_world(&test)?;
    let server = world
        .server
        .upgrade()
        .ok_or_else(|| GameTestError::World("The GameTest world has no server".to_string()))?;
    // Block use always hits the north face of the world, whatever the test's
    // rotation, so the banner hangs on the north side of the support block.
    let support_pos = test.absolute_pos(&SUPPORT);
    let banner_pos = support_pos.north();
    let map_id = server.next_map_id();
    // A map only marks banners within 63 pixels of its centre, so centre it here.
    let map = server.map_manager.create_map(
        map_id,
        world.dimension.clone(),
        banner_pos.0.x,
        banner_pos.0.z,
        0,
    );
    let filled_map = ItemStack::new_with_component(
        1,
        &Item::FILLED_MAP,
        vec![(
            DataComponent::MapId,
            Some(MapIdImpl { id: map_id }.to_dyn()),
        )],
    );

    test.set_block_default(&SUPPORT, &Block::STONE).await?;
    let player = test
        .spawn_simulated_player("MapTester", Vector3::new(2.5, 1.0, 3.5), GameMode::Survival)
        .await?;
    player.set_held_item(Hand::Right, ItemStack::new(1, &Item::RED_BANNER))?;
    player.use_block(&support_pos, Hand::Right)?;
    test.assert_true(
        world.get_block(&banner_pos) == &Block::RED_WALL_BANNER,
        "The banner was not hung on the support block",
    )?;

    player.set_held_item(Hand::Right, filled_map)?;
    player.use_block(&banner_pos, Hand::Right)?;
    let (markers, icons) = map_with_banner_markers(&map);
    test.assert_true(
        markers == 1 && icons == [(MapDecorationType::BANNER_RED.id, None)],
        format!(
            "Using a map on a banner did not add a red banner marker: {markers} markers, {icons:?}"
        ),
    )?;

    player.use_block(&banner_pos, Hand::Right)?;
    let (markers, icons) = map_with_banner_markers(&map);
    test.assert_true(
        markers == 0 && icons.is_empty(),
        "Using the map on the marked banner again did not remove its marker",
    )?;

    player.use_block(&banner_pos, Hand::Right)?;
    let (markers, _) = map_with_banner_markers(&map);
    test.assert_true(markers == 1, "The banner could not be marked a second time")?;

    player.set_gamemode(GameMode::Creative)?;
    player.set_permission_level(PermissionLvl::Four)?;
    test.assert_true(
        player.break_block(&banner_pos)?,
        "The banner could not be broken",
    )?;
    test.start_sequence()
        .then_wait_until(move |test| {
            let map = map.clone();
            async move {
                let (markers, icons) = map_with_banner_markers(&map);
                test.assert_true(
                    markers == 0 && icons.is_empty(),
                    "The marker stayed on the map after its banner was removed",
                )
            }
        })
        .then_succeed();
    Ok(())
}
