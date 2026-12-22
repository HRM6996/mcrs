use bevy_ecs::prelude::{Has, Query};
use bevy_ecs::system::SystemParam;
use mcrs_minecraft_chunk::{BlockLight, SkyLight};
use mcrs_minecraft_engine_dimension::DimensionTypeConfig;
use mcrs_minecraft_engine_section::{SectionIndex, SectionStage};
use mcrs_voxel::{ColumnPos, SectionPos};

#[derive(SystemParam)]
pub struct LandedColumns<'w, 's> {
    dims: Query<'w, 's, (&'static SectionIndex, &'static DimensionTypeConfig)>,
    sections: Query<'w, 's, (&'static SectionStage, Has<BlockLight>, Has<SkyLight>)>,
}

impl LandedColumns<'_, '_> {
    #[must_use]
    pub fn landed(&self, column: ColumnPos) -> bool {
        self.sections_are(column, |_| true)
    }

    #[must_use]
    pub fn lit(&self, column: ColumnPos) -> bool {
        self.sections_are(column, |lit| lit)
    }

    fn sections_are(&self, column: ColumnPos, accepts: impl Fn(bool) -> bool) -> bool {
        let Ok((index, rows)) = self.dims.single() else {
            return false;
        };
        let first = rows.min_y >> SectionPos::BITS;
        (first..first + rows.section_count as i32).all(|y| {
            index
                .get(SectionPos::new(column.x, y, column.z))
                .and_then(|section| self.sections.get(section).ok())
                .is_some_and(|(stage, block, sky)| {
                    *stage == SectionStage::Loaded && accepts(block && sky)
                })
        })
    }
}
