//! #6120: one-step undoable creation of an indexable milling tool from a
//! cutter body component, a shared group insert (with optional per-seat
//! overrides), and a seat count. Keeps tool definition, physical assembly,
//! and machine tool number separate (no tool number is assigned here).

use flecs_ecs::prelude::World;

use camcraft_tools::component_geometry::ComponentGeometry;
use camcraft_tools::milling_cutter::{MillingBody, SeatAssignment, derive_seats};
use camcraft_tools::tool_assembly::Mount;

use crate::commands::{AddTool, Command, CommandError};
use crate::component_library::LibraryComponent;
use crate::model;
use crate::schema::{AssemblyLink, DocumentComponent, LibraryRef, ToolAssembly, ToolBody};
use crate::tool_assembly::{self as ta, components, set_assembly, table_set};
use crate::tool_body::{self, BodyFrame, build_spun};
use crate::tools::{Tool, ToolKind};

/// Create an indexable mill in the document: ensures the body and insert
/// rows exist in `DocumentComponents`, adds the derived `Tool` (without
/// assigning a machine tool number), and attaches its `ToolAssembly` in
/// one undoable step.
pub struct CreateIndexableMill {
    tool_name: String,
    prev_components: Vec<DocumentComponent>,
    next_components: Vec<DocumentComponent>,
    add_tool: AddTool,
    assembly: ToolAssembly,
    body: Option<ToolBody>,
}

impl CreateIndexableMill {
    /// Build and validate the indexable mill command.
    ///
    /// Refuses by name:
    /// - empty or duplicate tool name;
    /// - body without `MillingBody` facts;
    /// - any incomplete or incompatible seat (via [`derive_seats`]);
    /// - invalid seat count or tool geometry.
    pub fn new(
        world: &World,
        tool_name: &str,
        body: &LibraryComponent,
        group_insert: Option<&LibraryComponent>,
        seat_count: u32,
        overrides: &[(String, Option<&LibraryComponent>)],
    ) -> Result<Self, CommandError> {
        let tool_name = tool_name.trim();
        if tool_name.is_empty() {
            return Err(CommandError::Invalid(
                "the indexable mill needs a name".into(),
            ));
        }
        let Some(mut spec) = body.milling else {
            return Err(CommandError::Invalid(format!(
                "component '{}' has no indexable cutter body facts",
                body.component.name()
            )));
        };
        spec.seat_count = Some(seat_count);

        // Validate group + per-seat overrides: incomplete or incompatible seats
        // stay unresolved and are refused by name.
        let mut seat_assign = SeatAssignment {
            group_insert: group_insert.map(|i| &i.component),
            overrides: Vec::with_capacity(overrides.len()),
        };
        for (port, ov) in overrides {
            seat_assign
                .overrides
                .push((port.clone(), ov.map(|i| &i.component)));
        }
        let cutter = derive_seats(&body.component, &spec, &seat_assign)
            .map_err(|e| CommandError::Invalid(e.to_string()))?;

        // Pick the primary insert for assembly mounting and running data.
        let primary_insert = group_insert
            .or_else(|| overrides.iter().find_map(|(_, ov)| *ov))
            .ok_or_else(|| {
                CommandError::Invalid("pick a compatible insert for the cutter body".into())
            })?;

        // Build base tool record from the insert's running data.
        let mut base = base_milling_tool();
        let mut insert_grade = None;
        if let Some(run) = &primary_insert.running {
            base.tool_material = run.tool_material;
            base.cutting = run.cutting.clone();
            insert_grade.clone_from(&run.insert_grade);
            if let Some(first) = run.cutting.first() {
                base.rpm = first.rpm;
                base.feed = first.feed;
            }
        }
        let mut tool = cutter
            .tool(&base)
            .map_err(|e| CommandError::Invalid(e.to_string()))?;
        if let Some(facts) = tool.indexable.as_mut() {
            facts.insert_grade = insert_grade;
        }

        // Prepare document components table (copy body with chosen seat_count
        // if needed, and insert).
        let prev_components = components(world);
        let mut next_components = prev_components.clone();

        let body_row = body_row_with_seats(body, spec, seat_count, &next_components)?;
        let body_id = body_row.component.id().to_owned();
        if !next_components.iter().any(|r| r.component.id() == body_id) {
            next_components.push(body_row);
        }

        let insert_id = primary_insert.component.id().to_owned();
        if !next_components
            .iter()
            .any(|r| r.component.id() == insert_id)
        {
            next_components.push(linked_row(primary_insert));
        }
        for (_, ov) in overrides {
            if let Some(ins) = ov
                && !next_components
                    .iter()
                    .any(|r| r.component.id() == ins.component.id())
            {
                next_components.push(linked_row(ins));
            }
        }

        // Build assembly stack: body (root) -> primary insert on first seat port.
        let first_port = body
            .component
            .ports()
            .first()
            .copied()
            .unwrap_or("CSW1")
            .to_owned();
        let links = vec![
            AssemblyLink {
                component: body_id,
                mount: None,
            },
            AssemblyLink {
                component: insert_id,
                mount: Some(Mount {
                    parent: 0,
                    port: Some(first_port),
                    z_rot_deg: 0.0,
                    projection_mm: None,
                }),
            },
        ];

        // Resolve body geometry through the standard assembly derivation so
        // ToolBody matches what the collision laws judge.
        let derived_body = ta::derive(tool_name, &tool, &links, &next_components)
            .ok()
            .and_then(|d| d.body)
            .or_else(|| body_from_component(&body.geometry));

        let add_tool = AddTool::new(world, tool_name, tool)?;
        Ok(Self {
            tool_name: tool_name.to_owned(),
            prev_components,
            next_components,
            add_tool,
            assembly: ToolAssembly(links),
            body: derived_body,
        })
    }
}

impl Command for CreateIndexableMill {
    fn apply(&self, world: &World) {
        table_set(world, self.next_components.clone());
        self.add_tool.apply(world);
        if let Some(entity) = model::find_by_name(world, &self.tool_name) {
            set_assembly(world, &entity, Some(&self.assembly));
            tool_body::set_body(world, &entity, self.body.as_ref());
        }
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.tool_name) {
            set_assembly(world, &entity, None);
            tool_body::set_body(world, &entity, None);
        }
        self.add_tool.invert(world);
        table_set(world, self.prev_components.clone());
    }
}

fn linked_row(entry: &LibraryComponent) -> DocumentComponent {
    let mut row = entry.clone().into_row();
    row.library_ref = Some(LibraryRef {
        id: entry.component.id().to_owned(),
        content_hash: entry.content_hash(),
    });
    row
}

fn body_row_with_seats(
    body: &LibraryComponent,
    spec: MillingBody,
    seat_count: u32,
    existing: &[DocumentComponent],
) -> Result<DocumentComponent, CommandError> {
    if body.milling.and_then(|m| m.seat_count) == Some(seat_count) {
        return Ok(linked_row(body));
    }
    // Custom seat count gets its own user component id so we never mutate
    // a shared library body row with a different seat count.
    let base_slug = body.component.id().trim_start_matches("builtin:");
    let mut id = format!("user:{base_slug}-{seat_count}z");
    let mut n = 2u32;
    while existing.iter().any(|r| r.component.id() == id) {
        id = format!("user:{base_slug}-{seat_count}z-{n}");
        n += 1;
    }
    let name = format!("{} ({seat_count} seats)", body.component.name());
    let comp =
        camcraft_tools::component::ToolComponent::new(&id, &name, body.component.kind().clone())
            .map_err(|e| {
                CommandError::Invalid(format!("cutter body '{}': {e}", body.component.name()))
            })?;
    Ok(DocumentComponent {
        milling: Some(spec),
        ..DocumentComponent::new(comp, body.geometry.clone())
    })
}

fn body_from_component(geometry: &ComponentGeometry) -> Option<ToolBody> {
    let b = geometry.body()?;
    let spun = b.profile().clone();
    let mut tb = build_spun(spun);
    tb.source = ta::ASSEMBLY_SOURCE.to_owned();
    if let BodyFrame::Spindle { .. } = &tb.frame {
        return Some(tb);
    }
    None
}

fn base_milling_tool() -> Tool {
    crate::tools::catalog()
        .into_iter()
        .map(|(_, t)| t)
        .find(|t| t.kind == ToolKind::EndMill)
        .unwrap_or_else(|| Tool {
            kind: ToolKind::EndMill,
            diameter: 10.0,
            corner_r: 0.0,
            tip_angle: 0.0,
            thread_form: Default::default(),
            pitch: 0.0,
            pitch_min: 0.0,
            thread_hand: Default::default(),
            cutter_hand: Default::default(),
            nose_radius: 0.0,
            width: 0.0,
            flute_len: 10.0,
            shank_d: 10.0,
            shank_len: 20.0,
            holder_d: 30.0,
            holder_len: 30.0,
            material_group: "aluminum".into(),
            rpm: 4000.0,
            feed: 1200.0,
            tool_material: None,
            flutes: Some(4),
            center_cutting: false,
            orientation: None,
            catalog: Default::default(),
            cutting: Vec::new(),
            outline: Vec::new(),
            turning: None,
            tip_form: Default::default(),
            tip_diameter: 0.0,
            form: None,
            indexable: None,
        })
}
