//! Opt-in, visual-only example of Bevy's file-backed custom material pipeline.
use bevy::{
    asset::AssetLoadFailedEvent,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{AsBindGroup, CachedPipelineState, PipelineCache, PipelineDescriptor},
    },
    shader::{Shader, ShaderCacheError, ShaderRef},
};
use std::collections::HashMap;

pub const SHADER_PREVIEW_PATH: &str = "shaders/preview.wgsl";

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct PreviewMaterial {}

impl Material for PreviewMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER_PREVIEW_PATH.into()
    }

    // A broken preview must not leave an invisible occluder or shadow.
    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

pub struct ShaderPreviewPlugin<S: States>(pub S);

impl<S: States> Plugin for ShaderPreviewPlugin<S> {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<PreviewMaterial>::default())
            .add_systems(OnEnter(self.0.clone()), spawn_preview::<S>)
            .add_systems(Update, report_load_failures);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, report_pipeline_state.in_set(RenderSystems::Cleanup));
        }
    }
}

fn spawn_preview<S: States>(
    mut commands: Commands,
    state: Res<State<S>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PreviewMaterial>>,
) {
    commands.spawn((
        Name::new("WGSL preview"),
        DespawnOnExit(state.get().clone()),
        Mesh3d(meshes.add(Cuboid::new(1.5, 1.5, 1.5))),
        MeshMaterial3d(materials.add(PreviewMaterial {})),
        Transform::from_xyz(2.5, 0.75, 0.),
    ));
}

fn report_load_failures(mut failures: MessageReader<AssetLoadFailedEvent<Shader>>) {
    for failure in failures.read() {
        if failure.path.path() == std::path::Path::new(SHADER_PREVIEW_PATH) {
            warn!(module="game_rendering", content=%failure.path, error=%failure.error,
                "Shader preview asset failed to load; continuing without preview");
        }
    }
}

fn report_pipeline_state(
    server: Res<AssetServer>,
    cache: Res<PipelineCache>,
    mut reported: Local<HashMap<usize, bool>>,
) {
    let Some(shader) = server.get_handle::<Shader>(SHADER_PREVIEW_PATH) else {
        return;
    };
    // Associate Bevy's compiled pipeline with its asset path. The native
    // shader-module error itself does not necessarily include that path.
    for (index, pipeline) in cache.pipelines().enumerate() {
        let PipelineDescriptor::RenderPipelineDescriptor(descriptor) = &pipeline.descriptor else {
            continue;
        };
        if !descriptor
            .fragment
            .as_ref()
            .is_some_and(|fragment| fragment.shader.id() == shader.id())
        {
            continue;
        }
        match &pipeline.state {
            CachedPipelineState::Ok(_) => {
                if reported.insert(index, true) != Some(true) {
                    info!(
                        module = "game_rendering",
                        content = SHADER_PREVIEW_PATH,
                        pipeline = index,
                        "Shader preview pipeline ready"
                    );
                }
            }
            CachedPipelineState::Err(
                ShaderCacheError::CreateShaderModule(error)
                | ShaderCacheError::ProcessShaderError(error),
            ) => {
                if reported.insert(index, false) != Some(false) {
                    error!(module="game_rendering", content=SHADER_PREVIEW_PATH, pipeline=index, %error,
                        "Shader preview pipeline compilation failed; continuing without preview");
                }
            }
            // Loading is asynchronous, and Bevy retries a pending shader.
            _ => {
                reported.remove(&index);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
    enum Phase {
        #[default]
        Loading,
        Active,
    }

    #[test]
    fn preview_lifecycle_is_visual_only() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .init_state::<Phase>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<PreviewMaterial>>()
            .add_systems(OnEnter(Phase::Active), spawn_preview::<Phase>);
        for (phase, expected) in [(Phase::Active, 1), (Phase::Loading, 0), (Phase::Active, 1)] {
            app.world_mut()
                .resource_mut::<NextState<Phase>>()
                .set(phase);
            app.update();
            let world = app.world_mut();
            let mut query = world.query::<(
                &MeshMaterial3d<PreviewMaterial>,
                Has<game_core::BodyKind>,
                Has<game_core::SurfaceMaterial>,
            )>();
            let previews: Vec<_> = query.iter(world).collect();
            assert_eq!(previews.len(), expected);
            assert!(previews.iter().all(|(_, body, surface)| !body && !surface));
        }
    }
}
