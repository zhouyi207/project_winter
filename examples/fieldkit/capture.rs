use super::{Catalog, Exhibit, View};
use bevy::{
    camera::RenderTarget,
    prelude::*,
    render::{
        render_resource::{TextureFormat, TextureUsages},
        view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    },
};
use std::{collections::VecDeque, fs, path::PathBuf};

#[derive(Resource)]
pub(super) struct Batch {
    folder: PathBuf,
    queue: VecDeque<View>,
    image: Handle<Image>,
    frames: u32,
    ready_frames: u32,
    pending: bool,
}

impl Batch {
    pub(super) fn new(folder: PathBuf, catalog: &Catalog, filter: Option<&str>) -> Self {
        fs::create_dir_all(&folder).expect("Cannot create review directory");
        let mut queue = VecDeque::new();
        for (item, entry) in catalog.0.iter().enumerate() {
            if filter.is_some_and(|id| id != entry.id) {
                continue;
            }
            for clip in 0..entry.clips.len().max(1) {
                queue.push_back(View {
                    item,
                    clip,
                    ..default()
                });
            }
            if entry.bones > 0 {
                queue.push_back(View {
                    item,
                    skeleton: true,
                    ..default()
                });
            }
            queue.push_back(View {
                item,
                lod: 1,
                ..default()
            });
        }
        if filter.is_none() && super::camp::available(catalog) {
            queue.push_back(View {
                camp: true,
                ..default()
            });
        }
        Self {
            folder,
            queue,
            image: default(),
            frames: 0,
            ready_frames: 0,
            pending: false,
        }
    }

    pub(super) fn target(&mut self, images: &mut Assets<Image>) -> RenderTarget {
        let mut image = Image::new_target_texture(1280, 800, TextureFormat::Rgba8UnormSrgb, None);
        image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        self.image = images.add(image);
        RenderTarget::Image(self.image.clone().into())
    }
}

pub(super) fn record(
    mut commands: Commands,
    mut batch: ResMut<Batch>,
    mut view: ResMut<View>,
    catalog: Res<Catalog>,
    exhibits: Query<&Exhibit>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(&next) = batch.queue.front() else {
        exit.write(AppExit::Success);
        return;
    };
    if batch.pending {
        return;
    }
    if *view != next {
        *view = next;
        return;
    }
    batch.frames += 1;
    let item = &catalog.0[view.item];
    assert!(batch.frames < 600, "Loading timed out: {}", item.id);
    if exhibits.is_empty() || exhibits.iter().any(|exhibit| !exhibit.ready) {
        return;
    }
    // Leave several frames after instance creation for GPU uploads and skinning.
    batch.ready_frames += 1;
    if batch.ready_frames < 8 {
        return;
    }
    let suffix = if view.skeleton {
        "_rig".to_owned()
    } else if view.lod == 1 {
        "_far".to_owned()
    } else if view.clip > 0 {
        format!("_{}", item.clips[view.clip].name)
    } else {
        String::new()
    };
    let path = if view.camp {
        batch.folder.join("field_view.png")
    } else {
        batch.folder.join(format!("{}{suffix}.png", item.id))
    };
    batch.pending = true;
    commands
        .spawn(Screenshot::image(batch.image.clone()))
        .observe(save_to_disk(path))
        .observe(|_: On<ScreenshotCaptured>, mut batch: ResMut<Batch>| {
            batch.queue.pop_front();
            batch.pending = false;
            batch.frames = 0;
            batch.ready_frames = 0;
        });
}
