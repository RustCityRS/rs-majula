use crate::pack::pack_registry::PackRegistry;
use crate::pack::packed_data::PackedData;
use tracing::debug;

pub fn pack_categories(registry: &PackRegistry) -> anyhow::Result<PackedData> {
    let category = &registry.category;

    debug!("  Found {} .categories", category.max);

    let mut server = PackedData::new(category.max);

    for id in 0..category.max {
        let Some(debugname) = category.get_by_id(id) else {
            server.skip_entry();
            continue;
        };
        server.start_entry();

        // 1
        server.p1(1);
        server.pjstr(debugname);

        // done
        server.finish_entry();
    }

    Ok(server)
}
