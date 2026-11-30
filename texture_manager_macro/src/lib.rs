use proc_macro::TokenStream;
use quote::quote;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use syn::{parse_macro_input, LitStr};
use texture_helpers::AutotileKind;
use walkdir::WalkDir;

#[derive(Debug, Clone)]
struct AutotileEntry {
    field_name: String,
    file_path: String,
    id: String,
    kind: AutotileKind,
}

#[derive(Debug, Clone)]
struct SingleTileEntry {
    field_name: String,
    id: String,
    file_path: String,
}

#[derive(Debug)]
struct FolderNode {
    textures: Vec<(String, String)>,
    texture_arrays: Vec<(String, Vec<String>)>,
    autotiles: Vec<AutotileEntry>,
    single_tiles: Vec<SingleTileEntry>,
    subfolders: BTreeMap<String, FolderNode>,
}

impl FolderNode {
    fn new() -> Self {
        FolderNode {
            textures: Vec::new(),
            texture_arrays: Vec::new(),
            autotiles: Vec::new(),
            single_tiles: Vec::new(),
            subfolders: BTreeMap::new(),
        }
    }
}

fn sanitize_ident(name: &str) -> String {
    name.replace('-', "_").replace('.', "_").replace(' ', "_")
}

fn strip_autotile_suffix(name: &str) -> &str {
    match AutotileKind::from_file_stem(name) {
        Some(kind) => &name[..name.len() - kind.suffix().len() - 1],
        None => name,
    }
}

fn autotile_kind_tokens(kind: AutotileKind) -> proc_macro2::TokenStream {
    match kind {
        AutotileKind::J11 => quote! { texture_helpers::AutotileKind::J11 },
        AutotileKind::J7 => quote! { texture_helpers::AutotileKind::J7 },
    }
}

fn parse_frame_or_variant(file_stem: &str) -> Option<(String, usize)> {
    if AutotileKind::from_file_stem(file_stem).is_some() {
        return None;
    }

    if let Some(pos) = file_stem.rfind("_f") {
        let base = &file_stem[..pos];
        let num_str = &file_stem[pos + 2..];
        if let Ok(num) = num_str.parse::<usize>() {
            return Some((base.to_string(), num));
        }
    }

    if let Some(pos) = file_stem.rfind("_v") {
        let base = &file_stem[..pos];
        let num_str = &file_stem[pos + 2..];
        if let Ok(num) = num_str.parse::<usize>() {
            return Some((base.to_string(), num));
        }
    }

    None
}

fn png_dimensions(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut header = [0u8; 24];
    std::fs::File::open(path).ok()?.read_exact(&mut header).ok()?;
    if header[..8] != [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] || &header[12..16] != b"IHDR"
    {
        return None;
    }
    let w = u32::from_be_bytes(header[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(header[20..24].try_into().ok()?);
    Some((w, h))
}

fn check_square_size(disk_path: &Path, display: &str, what: &str, expected: u32, errors: &mut Vec<String>) {
    let is_png = disk_path
        .extension()
        .map_or(false, |e| e.to_string_lossy().eq_ignore_ascii_case("png"));
    if !is_png {
        return;
    }
    if let Some((w, h)) = png_dimensions(disk_path) {
        if w != expected || h != expected {
            errors.push(format!(
                "wrong image size for {} {}: expected {}x{} but the file is {}x{}",
                what, display, expected, expected, w, h
            ));
        }
    }
}

fn check_tile_multiple_size(disk_path: &Path, display: &str, what: &str, unit: u32, errors: &mut Vec<String>) {
    let is_png = disk_path
        .extension()
        .map_or(false, |e| e.to_string_lossy().eq_ignore_ascii_case("png"));
    if !is_png {
        return;
    }
    if let Some((w, h)) = png_dimensions(disk_path) {
        if w == 0 || h == 0 || w % unit != 0 || h % unit != 0 {
            errors.push(format!(
                "wrong image size for {} {}: the size must be a multiple of {}x{} but the file is {}x{}",
                what, display, unit, unit, w, h
            ));
        }
    }
}

fn build_folder_tree(
    assets_path: &Path,
    assets_folder_str: &str,
    errors: &mut Vec<String>,
) -> FolderNode {
    let mut root = FolderNode::new();

    if !assets_path.exists() {
        return root;
    }

    let mut files_by_dir: BTreeMap<String, Vec<(String, String, String, String)>> =
        BTreeMap::new();

    for entry in WalkDir::new(assets_path).min_depth(1) {
        if let Ok(entry) = entry {
            let path = entry.path();

            if path.is_file() {
                if let Some(extension) = path.extension() {
                    let ext = extension.to_string_lossy().to_lowercase();
                    if ext == "png" || ext == "jpg" || ext == "jpeg" || ext == "bmp" || ext == "gif"
                    {
                        if let Some(file_stem) = path.file_stem() {
                            let file_stem_str = file_stem.to_string_lossy().to_string();

                            let relative_path = path
                                .strip_prefix(assets_path)
                                .unwrap()
                                .to_string_lossy()
                                .to_string();

                            let full_path = format!("{}/{}", assets_folder_str, relative_path);
                            let id = Path::new(&relative_path)
                                .with_extension("")
                                .to_string_lossy()
                                .replace('\\', "/");

                            let parent_relative = path
                                .parent()
                                .unwrap()
                                .strip_prefix(assets_path)
                                .unwrap()
                                .to_string_lossy()
                                .to_string();

                            files_by_dir
                                .entry(parent_relative.clone())
                                .or_insert_with(Vec::new)
                                .push((file_stem_str, full_path, parent_relative, id));
                        }
                    }
                }
            }
        }
    }

    for (_dir_path, files) in files_by_dir {
        let mut grouped: BTreeMap<String, BTreeMap<usize, (String, String)>> = BTreeMap::new();
        let mut singles: Vec<(String, String, String, String)> = Vec::new();

        for (file_stem, full_path, parent_relative, id) in files {
            let is_tile_frame = id.starts_with("tiles/") && split_frame(&id).1.is_some();
            if let (false, Some((basename, index))) = (is_tile_frame, parse_frame_or_variant(&file_stem)) {
                grouped
                    .entry(basename)
                    .or_insert_with(BTreeMap::new)
                    .insert(index, (full_path.clone(), parent_relative.clone()));
            } else {
                singles.push((file_stem, full_path, parent_relative, id));
            }
        }

        for (basename, indexed_files) in grouped {
            let mut sorted_files: Vec<(usize, String, String)> = indexed_files
                .into_iter()
                .map(|(idx, (path, parent))| (idx, path, parent))
                .collect();
            sorted_files.sort_by_key(|(idx, _, _)| *idx);

            if !sorted_files.is_empty() {
                let parent_relative = sorted_files[0].2.clone();
                let field_name = sanitize_ident(&basename);
                let paths: Vec<String> =
                    sorted_files.into_iter().map(|(_, path, _)| path).collect();

                let mut current_node = &mut root;
                if !parent_relative.is_empty() {
                    for component in Path::new(&parent_relative).components() {
                        let folder_name = component.as_os_str().to_string_lossy().to_string();
                        current_node = current_node
                            .subfolders
                            .entry(folder_name)
                            .or_insert_with(FolderNode::new);
                    }
                }

                current_node.texture_arrays.push((field_name, paths));
            }
        }

        for (file_stem, full_path, parent_relative, id) in singles {
            let autotile_kind = AutotileKind::from_file_stem(&file_stem);
            let field_name = sanitize_ident(strip_autotile_suffix(&file_stem));
            let id = strip_autotile_suffix(&id).to_string();

            let mut current_node = &mut root;
            if !parent_relative.is_empty() {
                for component in Path::new(&parent_relative).components() {
                    let folder_name = component.as_os_str().to_string_lossy().to_string();
                    current_node = current_node
                        .subfolders
                        .entry(folder_name)
                        .or_insert_with(FolderNode::new);
                }
            }

            let disk_path = assets_path.join(full_path.strip_prefix(assets_folder_str).unwrap().trim_start_matches('/'));
            if let Some(kind) = autotile_kind {
                check_square_size(&disk_path, &full_path, "autotile sheet", kind.pixel_size() as u32, errors);
                current_node.autotiles.push(AutotileEntry {
                    field_name,
                    file_path: full_path,
                    id,
                    kind,
                });
            } else {
                if id.starts_with("tiles/") {
                    if !id.starts_with("tiles/decorations/") {
                        check_tile_multiple_size(&disk_path, &full_path, "single tile", texture_helpers::TILE_SIZE as u32, errors);
                    }
                    current_node.single_tiles.push(SingleTileEntry {
                        field_name: field_name.clone(),
                        id: id.clone(),
                        file_path: full_path.clone(),
                    });
                }
                current_node.textures.push((field_name, full_path));
            }
        }
    }

    root
}

fn check_name_collisions(folder_path: &str, node: &FolderNode, errors: &mut Vec<String>) {
    let mut sources: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (name, path) in &node.textures {
        sources.entry(name).or_default().push(path.clone());
    }
    for (name, paths) in &node.texture_arrays {
        sources.entry(name).or_default().push(format!("{} (animation frames)", paths.join(", ")));
    }
    for entry in &node.autotiles {
        sources.entry(&entry.field_name).or_default().push(entry.file_path.clone());
    }
    let subfolder_names: Vec<(String, &String)> = node
        .subfolders
        .keys()
        .map(|name| (sanitize_ident(name), name))
        .collect();
    for (name, folder) in &subfolder_names {
        sources.entry(name).or_default().push(format!("folder {}/", folder));
    }

    let folder = if folder_path.is_empty() { "the assets root" } else { folder_path };
    for (name, files) in sources {
        if files.len() > 1 {
            errors.push(format!(
                "texture name collision in {}: these all become `{}`: {}. Rename one of them.",
                folder,
                name,
                files.join(", ")
            ));
        }
    }
}

struct AutotileAccess {
    id: String,
    kind: AutotileKind,
    file: String,
    access: proc_macro2::TokenStream,
}

struct SingleAccess {
    id: String,
    file: String,
    access: proc_macro2::TokenStream,
}

struct Tileset<K> {
    id: String,
    kind: K,
    seasonal: bool,
    file: String,
    default: proc_macro2::TokenStream,
    summer: proc_macro2::TokenStream,
    winter: proc_macro2::TokenStream,
    summer_frames: Vec<proc_macro2::TokenStream>,
    winter_frames: Vec<proc_macro2::TokenStream>,
}

fn split_season(id: &str) -> (&str, Option<&'static str>) {
    for season in ["summer", "winter"] {
        if let Some(base) = id.strip_suffix(&format!("_{season}")) {
            return (base, Some(season));
        }
    }
    (id, None)
}

fn split_frame(id: &str) -> (&str, Option<usize>) {
    if let Some(pos) = id.rfind("_f") {
        if let Ok(n) = id[pos + 2..].parse::<usize>() {
            return (&id[..pos], Some(n));
        }
    }
    (id, None)
}

type FrameItem<K> = (String, K, String, Vec<proc_macro2::TokenStream>);

fn group_frames<K: Copy + PartialEq>(
    items: Vec<(String, K, String, proc_macro2::TokenStream)>,
    what: &str,
    errors: &mut Vec<String>,
) -> Vec<FrameItem<K>> {
    let mut groups: Vec<(String, K, String, Vec<(usize, proc_macro2::TokenStream)>, bool)> = Vec::new();
    for (id, kind, file, access) in items {
        let (base, frame) = split_frame(&id);
        let base = base.to_owned();
        let has_frame = frame.is_some();
        let index = frame.unwrap_or(0);
        match groups.iter_mut().find(|g| g.0 == base) {
            Some(g) => {
                if g.1 != kind {
                    errors.push(format!("animated {what} `{base}` mixes sheet kinds. All of its frames must be the same kind."));
                }
                if g.4 != has_frame {
                    errors.push(format!(
                        "{what} `{base}` exists both as a plain file and as numbered frames (`{base}_f0`, ...). Pick one."
                    ));
                }
                g.3.push((index, access));
            }
            None => groups.push((base, kind, file, vec![(index, access)], has_frame)),
        }
    }
    groups
        .into_iter()
        .map(|(id, kind, file, mut frames, _)| {
            frames.sort_by_key(|f| f.0);
            (id, kind, file, frames.into_iter().map(|f| f.1).collect())
        })
        .collect()
}

fn fold_seasonal<K: Copy + PartialEq + std::fmt::Debug>(
    items: Vec<FrameItem<K>>,
    what: &str,
    errors: &mut Vec<String>,
) -> Vec<Tileset<K>> {
    #[derive(Default)]
    struct Group<K> {
        files: Vec<(Option<&'static str>, K, String, Vec<proc_macro2::TokenStream>)>,
    }
    let mut groups: BTreeMap<String, Group<K>> = BTreeMap::new();
    for (id, kind, file, frames) in items {
        let (base, season) = split_season(&id);
        groups
            .entry(base.to_owned())
            .or_insert_with(|| Group { files: Vec::new() })
            .files
            .push((season, kind, file, frames));
    }
    let mut out = Vec::new();
    for (id, group) in groups {
        let find = |s: Option<&str>| group.files.iter().find(|f| f.0 == s);
        let (base, summer, winter) = (find(None), find(Some("summer")), find(Some("winter")));
        let kind = group.files[0].1;
        if group.files.iter().any(|f| f.1 != kind) {
            let files: Vec<String> = group.files.iter().map(|f| f.2.clone()).collect();
            errors.push(format!(
                "seasonal {what} `{id}` mixes sheet kinds: {}. All of its files must be the same kind.",
                files.join(", ")
            ));
            continue;
        }
        match (summer, winter) {
            (Some(s), None) | (None, Some(s)) => {
                let missing = if summer.is_some() { "winter" } else { "summer" };
                errors.push(format!(
                    "seasonal {what} `{id}` has {} but no `{id}_{missing}` variant. Add it, or rename the file.",
                    s.2
                ));
                continue;
            }
            (Some(s), Some(w)) => {
                let d = base.unwrap_or(s);
                out.push(Tileset {
                    id,
                    kind,
                    seasonal: true,
                    file: d.2.clone(),
                    default: d.3[0].clone(),
                    summer: s.3[0].clone(),
                    winter: w.3[0].clone(),
                    summer_frames: s.3.clone(),
                    winter_frames: w.3.clone(),
                });
            }
            (None, None) => {
                let b = base.expect("a group always has at least one file");
                out.push(Tileset {
                    id,
                    kind,
                    seasonal: false,
                    file: b.2.clone(),
                    default: b.3[0].clone(),
                    summer: b.3[0].clone(),
                    winter: b.3[0].clone(),
                    summer_frames: b.3.clone(),
                    winter_frames: b.3.clone(),
                });
            }
        }
    }
    out
}

fn shape(node: &FolderNode) -> String {
    let mut parts: Vec<String> = node.textures.iter().map(|t| format!("t:{}", t.0)).collect();
    parts.extend(node.texture_arrays.iter().map(|t| format!("a:{}", t.0)));
    parts.extend(node.autotiles.iter().map(|t| format!("j:{}:{:?}", t.field_name, t.kind)));
    parts.extend(node.single_tiles.iter().map(|t| format!("s:{}", t.field_name)));
    parts.extend(node.subfolders.iter().map(|(name, sub)| format!("f:{name}({})", shape(sub))));
    parts.sort();
    parts.join(",")
}

fn generate_struct_for_folder(
    folder_path: &str,
    node: &FolderNode,
    field_path: &[syn::Ident],
    shapes: &mut HashMap<String, syn::Ident>,
    nested_structs: &mut Vec<proc_macro2::TokenStream>,
    autotiles_out: &mut Vec<AutotileAccess>,
    singles_out: &mut Vec<SingleAccess>,
    errors: &mut Vec<String>,
) -> (syn::Ident, Option<proc_macro2::TokenStream>, proc_macro2::TokenStream) {
    check_name_collisions(folder_path, node, errors);

    let struct_name_str = if folder_path.is_empty() {
        "TextureManager".to_string()
    } else {
        format!("{}Manager", sanitize_ident(folder_path))
    };
    let shape_key = shape(node);
    let is_new = !shapes.contains_key(&shape_key);
    let struct_name = shapes
        .entry(shape_key)
        .or_insert_with(|| syn::Ident::new(&struct_name_str, proc_macro2::Span::call_site()))
        .clone();

    let mut field_declarations = Vec::new();
    let mut load_statements = Vec::new();

    let mut sorted_textures = node.textures.clone();
    sorted_textures.sort_by(|a, b| a.0.cmp(&b.0));

    for (field_name, file_path) in &sorted_textures {
        let field_ident = syn::Ident::new(field_name, proc_macro2::Span::call_site());

        field_declarations.push(quote! {
            pub #field_ident: Texture2D
        });

        load_statements.push(quote! {
            #field_ident: rl.load_texture(thread, #file_path)
                .unwrap_or_else(|e| {
                    eprintln!("Warning: Failed to load texture: {} ({}), using fallback texture", #file_path, e);
                    rl.load_texture_from_image(thread, &fallback_image)
                        .expect("Failed to create texture from fallback image")
                })
        });
    }

    let mut sorted_arrays = node.texture_arrays.clone();
    sorted_arrays.sort_by(|a, b| a.0.cmp(&b.0));

    for (field_name, file_paths) in &sorted_arrays {
        let field_ident = syn::Ident::new(field_name, proc_macro2::Span::call_site());

        field_declarations.push(quote! {
            pub #field_ident: Vec<Texture2D>
        });

        let load_statements_for_array: Vec<_> = file_paths.iter().map(|path| {
            quote! {
                rl.load_texture(thread, #path)
                    .unwrap_or_else(|e| {
                        eprintln!("Warning: Failed to load texture: {} ({}), using fallback texture", #path, e);
                        rl.load_texture_from_image(thread, &fallback_image)
                            .expect("Failed to create texture from fallback image")
                    })
            }
        }).collect();

        load_statements.push(quote! {
            #field_ident: vec![#(#load_statements_for_array),*]
        });
    }

    let mut sorted_autotiles = node.autotiles.clone();
    sorted_autotiles.sort_by(|a, b| a.field_name.cmp(&b.field_name));

    for entry in &sorted_autotiles {
        let field_ident = syn::Ident::new(&entry.field_name, proc_macro2::Span::call_site());
        let file_path = &entry.file_path;
        let (tileset_type, kind_name) = match entry.kind {
            AutotileKind::J11 => (quote! { texture_helpers::J11TileSet }, "J11"),
            AutotileKind::J7 => (quote! { texture_helpers::J7TileSet }, "J7"),
        };

        field_declarations.push(quote! {
            pub #field_ident: #tileset_type
        });

        load_statements.push(quote! {
            #field_ident: #tileset_type::new(
                rl.load_texture(thread, #file_path)
                    .unwrap_or_else(|e| {
                        eprintln!("Warning: Failed to load {} tileset: {} ({}), using fallback texture", #kind_name, #file_path, e);
                        rl.load_texture_from_image(thread, &fallback_image)
                            .expect("Failed to create texture from fallback image")
                    })
            )
        });

        autotiles_out.push(AutotileAccess {
            id: entry.id.clone(),
            kind: entry.kind,
            file: entry.file_path.clone(),
            access: quote! { self #(.#field_path)* .#field_ident },
        });
    }

    for entry in &node.single_tiles {
        let field_ident = syn::Ident::new(&entry.field_name, proc_macro2::Span::call_site());
        singles_out.push(SingleAccess {
            id: entry.id.clone(),
            file: entry.file_path.clone(),
            access: quote! { self #(.#field_path)* .#field_ident },
        });
    }

    for (subfolder_name, subfolder_node) in &node.subfolders {
        let new_path = if folder_path.is_empty() {
            subfolder_name.clone()
        } else {
            format!("{}_{}", folder_path, subfolder_name)
        };

        let field_name = syn::Ident::new(
            &sanitize_ident(subfolder_name),
            proc_macro2::Span::call_site(),
        );

        let mut sub_field_path = field_path.to_vec();
        sub_field_path.push(field_name.clone());
        let (subfolder_type, subfolder_struct, subfolder_load) = generate_struct_for_folder(
            &new_path,
            subfolder_node,
            &sub_field_path,
            shapes,
            nested_structs,
            autotiles_out,
            singles_out,
            errors,
        );
        field_declarations.push(quote! {
            pub #field_name: #subfolder_type
        });

        load_statements.push(quote! {
            #field_name: #subfolder_load
        });

        nested_structs.extend(subfolder_struct);
    }

    let struct_def = quote! {
        pub struct #struct_name {
            #(#field_declarations),*
        }
    };

    let instantiation = quote! {
        #struct_name {
            #(#load_statements),*
        }
    };

    (struct_name, is_new.then_some(struct_def), instantiation)
}

#[proc_macro]
pub fn generate_texture_manager(input: TokenStream) -> TokenStream {
    let assets_folder = parse_macro_input!(input as LitStr);
    let assets_folder_str = assets_folder.value();

    let assets_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join(&assets_folder_str);

    let mut errors = Vec::new();
    let root_node = build_folder_tree(&assets_path, &assets_folder_str, &mut errors);

    let fallback_path = format!("{}/fallback.png", assets_folder_str);

    let mut nested_structs = Vec::new();
    let mut autotiles = Vec::new();
    let mut singles = Vec::new();
    let (_, main_struct, main_load) = generate_struct_for_folder(
        "",
        &root_node,
        &[],
        &mut HashMap::new(),
        &mut nested_structs,
        &mut autotiles,
        &mut singles,
        &mut errors,
    );

    let autotile_items = group_frames(
        autotiles.into_iter().map(|a| (a.id, a.kind, a.file, a.access)).collect(),
        "tileset",
        &mut errors,
    );
    let autotiles = fold_seasonal(autotile_items, "tileset", &mut errors);
    let single_items = group_frames(
        singles.into_iter().map(|a| (a.id, (), a.file, a.access)).collect(),
        "tile",
        &mut errors,
    );
    let singles = fold_seasonal(single_items, "tile", &mut errors);
    for t in &autotiles {
        if singles.iter().any(|s| s.id == t.id) {
            errors.push(format!("`{}` is both an autotile sheet and a single tile. Rename one of them.", t.id));
        }
    }

    if !errors.is_empty() {
        let compile_errors = errors
            .iter()
            .map(|msg| syn::Error::new(assets_folder.span(), msg).to_compile_error());
        return TokenStream::from(quote! { #(#compile_errors)* });
    }

    let ids: Vec<&String> = autotiles.iter().map(|a| &a.id).collect();
    let kinds: Vec<_> = autotiles.iter().map(|a| autotile_kind_tokens(a.kind)).collect();
    let accesses: Vec<&proc_macro2::TokenStream> = autotiles.iter().map(|a| &a.default).collect();
    let summer_accesses: Vec<&proc_macro2::TokenStream> = autotiles.iter().map(|a| &a.summer).collect();
    let winter_accesses: Vec<&proc_macro2::TokenStream> = autotiles.iter().map(|a| &a.winter).collect();

    let single_ids: Vec<&String> = singles.iter().map(|a| &a.id).collect();
    let single_accesses: Vec<&proc_macro2::TokenStream> = singles.iter().map(|a| &a.default).collect();
    let single_summer: Vec<&proc_macro2::TokenStream> = singles.iter().map(|a| &a.summer).collect();
    let single_winter: Vec<&proc_macro2::TokenStream> = singles.iter().map(|a| &a.winter).collect();

    let single_cells: Vec<(i32, i32)> = singles
        .iter()
        .map(|s| {
            let disk = assets_path.join(s.file.strip_prefix(&assets_folder_str).unwrap_or(&s.file).trim_start_matches('/'));
            png_dimensions(&disk)
                .map(|(w, h)| ((w as i32 / texture_helpers::TILE_SIZE).max(1), (h as i32 / texture_helpers::TILE_SIZE).max(1)))
                .unwrap_or((1, 1))
        })
        .collect();
    let single_cols: Vec<i32> = single_cells.iter().map(|c| c.0).collect();
    let single_rows: Vec<i32> = single_cells.iter().map(|c| c.1).collect();

    let single_arr = |frames: &Vec<proc_macro2::TokenStream>| quote! { [#(&#frames),*] };
    let auto_arr = |frames: &Vec<proc_macro2::TokenStream>| quote! { [#(&#frames as &dyn texture_helpers::Autotile),*] };
    let single_summer_arr: Vec<_> = singles.iter().map(|a| single_arr(&a.summer_frames)).collect();
    let single_winter_arr: Vec<_> = singles.iter().map(|a| single_arr(&a.winter_frames)).collect();
    let auto_summer_arr: Vec<_> = autotiles.iter().map(|a| auto_arr(&a.summer_frames)).collect();
    let auto_winter_arr: Vec<_> = autotiles.iter().map(|a| auto_arr(&a.winter_frames)).collect();

    let seasonal_ids: Vec<&String> = autotiles
        .iter()
        .filter(|a| a.seasonal)
        .map(|a| &a.id)
        .chain(singles.iter().filter(|a| a.seasonal).map(|a| &a.id))
        .collect();

    let mut backdrops: BTreeMap<String, [Vec<(usize, syn::Ident)>; 2]> = BTreeMap::new();
    for (field, _) in root_node.subfolders.get("backgrounds").map(|n| n.textures.as_slice()).unwrap_or_default() {
        let Some((stem, layer)) = field.rsplit_once("_l").and_then(|(s, n)| Some((s, n.parse().ok()?))) else { continue };
        let (name, season) = split_season(stem);
        let Some(season) = season else { continue };
        let slot = usize::from(season == "winter");
        backdrops.entry(name.to_owned()).or_default()[slot].push((layer, syn::Ident::new(field, proc_macro2::Span::call_site())));
    }
    let backdrop_names: Vec<&String> = backdrops.keys().collect();
    let backdrop_arms = backdrops.iter().flat_map(|(name, seasons)| {
        ["Summer", "Winter"].into_iter().zip(seasons).map(move |(season, layers)| {
            let mut layers = layers.clone();
            layers.sort_by_key(|l| l.0);
            let season = syn::Ident::new(season, proc_macro2::Span::call_site());
            let fields = layers.into_iter().map(|l| l.1);
            quote! { (#name, texture_helpers::TileSeason::#season) => vec![#(&self.backgrounds.#fields),*], }
        })
    });

    let expanded = quote! {
        pub use texture_helpers::{
            Autotile, AutotileKind, AutotileSheetInfo, J11TileSet, J7TileSet, Neighbors, TileSeason,
        };

        pub const AUTOTILE_SHEETS: &[texture_helpers::AutotileSheetInfo] = &[
            #(texture_helpers::AutotileSheetInfo { id: #ids, kind: #kinds }),*
        ];

        pub const BACKDROPS: &[&str] = &[#(#backdrop_names),*];

        pub const SINGLE_TILES: &[&str] = &[#(#single_ids),*];

        pub const SEASONAL_TILESETS: &[&str] = &[#(#seasonal_ids),*];

        pub const SINGLE_TILE_CELLS: &[(&str, i32, i32)] = &[#((#single_ids, #single_cols, #single_rows)),*];

        #(#nested_structs)*

        #main_struct

        impl TextureManager {
            pub fn load(rl: &mut RaylibHandle, thread: &RaylibThread) -> Self {
                let fallback_image = Image::load_image(#fallback_path)
                    .expect(&format!("Failed to load fallback texture at {} - this is required!", #fallback_path));

                #main_load
            }

            pub fn autotile_sheets(&self) -> Vec<(&'static str, &dyn texture_helpers::Autotile)> {
                vec![
                    #((#ids, &#accesses as &dyn texture_helpers::Autotile)),*
                ]
            }

            pub fn backdrop_layers(&self, name: &str, season: texture_helpers::TileSeason) -> Vec<&Texture2D> {
                match (name, season) {
                    #(#backdrop_arms)*
                    _ => Vec::new(),
                }
            }

            pub fn single_tile(&self, id: &str) -> Option<&Texture2D> {
                match id {
                    #(#single_ids => Some(&#single_accesses),)*
                    _ => None,
                }
            }

            pub fn single_tiles(&self) -> Vec<(&'static str, &Texture2D)> {
                vec![
                    #((#single_ids, &#single_accesses)),*
                ]
            }

            pub fn autotile(&self, id: &str) -> Option<&dyn texture_helpers::Autotile> {
                match id {
                    #(#ids => Some(&#accesses as &dyn texture_helpers::Autotile),)*
                    _ => None,
                }
            }

            pub fn autotile_in(&self, id: &str, season: texture_helpers::TileSeason) -> Option<&dyn texture_helpers::Autotile> {
                match season {
                    texture_helpers::TileSeason::Summer => match id {
                        #(#ids => Some(&#summer_accesses as &dyn texture_helpers::Autotile),)*
                        _ => None,
                    },
                    texture_helpers::TileSeason::Winter => match id {
                        #(#ids => Some(&#winter_accesses as &dyn texture_helpers::Autotile),)*
                        _ => None,
                    },
                }
            }

            pub fn autotile_sheets_in(&self, season: texture_helpers::TileSeason) -> Vec<(&'static str, &dyn texture_helpers::Autotile)> {
                match season {
                    texture_helpers::TileSeason::Summer => vec![
                        #((#ids, &#summer_accesses as &dyn texture_helpers::Autotile)),*
                    ],
                    texture_helpers::TileSeason::Winter => vec![
                        #((#ids, &#winter_accesses as &dyn texture_helpers::Autotile)),*
                    ],
                }
            }

            pub fn single_tile_in(&self, id: &str, season: texture_helpers::TileSeason) -> Option<&Texture2D> {
                match season {
                    texture_helpers::TileSeason::Summer => match id {
                        #(#single_ids => Some(&#single_summer),)*
                        _ => None,
                    },
                    texture_helpers::TileSeason::Winter => match id {
                        #(#single_ids => Some(&#single_winter),)*
                        _ => None,
                    },
                }
            }

            pub fn single_tile_frame_in(&self, id: &str, season: texture_helpers::TileSeason, frame: usize) -> Option<&Texture2D> {
                match season {
                    texture_helpers::TileSeason::Summer => match id {
                        #(#single_ids => { let f = #single_summer_arr; Some(f[frame % f.len()]) })*
                        _ => None,
                    },
                    texture_helpers::TileSeason::Winter => match id {
                        #(#single_ids => { let f = #single_winter_arr; Some(f[frame % f.len()]) })*
                        _ => None,
                    },
                }
            }

            pub fn single_tiles_frame_in(&self, season: texture_helpers::TileSeason, frame: usize) -> Vec<(&'static str, &Texture2D)> {
                match season {
                    texture_helpers::TileSeason::Summer => vec![#((#single_ids, { let f = #single_summer_arr; f[frame % f.len()] })),*],
                    texture_helpers::TileSeason::Winter => vec![#((#single_ids, { let f = #single_winter_arr; f[frame % f.len()] })),*],
                }
            }

            pub fn autotile_frame_in(&self, id: &str, season: texture_helpers::TileSeason, frame: usize) -> Option<&dyn texture_helpers::Autotile> {
                match season {
                    texture_helpers::TileSeason::Summer => match id {
                        #(#ids => { let f = #auto_summer_arr; Some(f[frame % f.len()]) })*
                        _ => None,
                    },
                    texture_helpers::TileSeason::Winter => match id {
                        #(#ids => { let f = #auto_winter_arr; Some(f[frame % f.len()]) })*
                        _ => None,
                    },
                }
            }

            pub fn autotile_sheets_frame_in(&self, season: texture_helpers::TileSeason, frame: usize) -> Vec<(&'static str, &dyn texture_helpers::Autotile)> {
                match season {
                    texture_helpers::TileSeason::Summer => vec![
                        #((#ids, { let f = #auto_summer_arr; f[frame % f.len()] })),*
                    ],
                    texture_helpers::TileSeason::Winter => vec![
                        #((#ids, { let f = #auto_winter_arr; f[frame % f.len()] })),*
                    ],
                }
            }

            pub fn single_tiles_in(&self, season: texture_helpers::TileSeason) -> Vec<(&'static str, &Texture2D)> {
                match season {
                    texture_helpers::TileSeason::Summer => vec![#((#single_ids, &#single_summer)),*],
                    texture_helpers::TileSeason::Winter => vec![#((#single_ids, &#single_winter)),*],
                }
            }
        }
    };

    TokenStream::from(expanded)
}
