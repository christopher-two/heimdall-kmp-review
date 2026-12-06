mod runner;
use gpui::Entity;
use gpui::{
    div, prelude::*, px, rgb, size, App, Application, Bounds, Context, PathPromptOptions, Window,
    WindowBounds, WindowOptions,
};
use gpui_component::{
    input::{InputState, TextInput},
    Root,
};
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

struct Dashboard {
    report: Option<Value>,
    error: Option<String>,
    page: usize,
    component_filter: usize,
    search_input: Entity<InputState>,
    active_query: String,
    selected_component: Option<Value>,
    report_path: Option<PathBuf>,
    project: Option<PathBuf>,
    auditing: bool,
    component_offset: usize,
}
impl Dashboard {
    fn load(&mut self, path: PathBuf) {
        self.project = None;
        self.component_offset = 0;
        self.active_query.clear();
        self.selected_component = None;
        self.report_path = Some(path.clone());
        match read_report(&path) {
            Ok(report) => {
                self.report = Some(report);
                self.error = None;
            }
            Err(error) => {
                self.report = None;
                self.error = Some(error);
            }
        }
    }
    fn choose_report(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Selecciona un informe JSON".into()),
        });
        cx.spawn(async move |this, cx| match answer.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |dashboard, cx| {
                        dashboard.load(path);
                        cx.notify();
                    });
                }
            }
            Ok(Ok(None)) => {}
            Ok(Err(error)) => {
                let _ = this.update(cx, |dashboard, cx| {
                    dashboard.error = Some(format!("No se pudo abrir el selector: {error}"));
                    cx.notify();
                });
            }
            Err(_) => {}
        })
        .detach();
    }
    fn choose_project(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Selecciona un proyecto Git".into()),
        });
        cx.spawn(async move |this, cx| match answer.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |view, cx| {
                        view.project = Some(path);
                        view.component_offset = 0;
                        view.active_query.clear();
                        view.selected_component = None;
                        view.report = None;
                        view.report_path = None;
                        view.error = None;
                        cx.notify();
                    });
                }
            }
            Ok(Err(e)) => {
                let _ = this.update(cx, |view, cx| {
                    view.error = Some(format!("No se pudo abrir el selector: {e}"));
                    cx.notify();
                });
            }
            _ => {}
        })
        .detach();
    }
    fn run_audit(&mut self, offset: usize, stay_in_components: bool, cx: &mut Context<Self>) {
        if self.auditing {
            return;
        }
        let Some(project) = self.project.clone() else {
            self.error = Some("Selecciona primero un proyecto.".into());
            cx.notify();
            return;
        };
        if !stay_in_components {
            self.component_filter = 0;
            self.active_query.clear();
        }
        let prior_snapshot = if stay_in_components {
            self.report
                .as_ref()
                .and_then(|r| r["snapshot_sha256"].as_str())
                .map(str::to_owned)
        } else {
            None
        };
        self.auditing = true;
        self.error = None;
        cx.notify();
        let task_project = project.clone();
        let kind = match self.component_filter {
            1 => Some("component"),
            2 => Some("screen"),
            3 => Some("root"),
            4 => Some("preview"),
            _ => None,
        };
        let query = self.active_query.clone();
        let task = cx
            .background_executor()
            .spawn(async move { runner::audit(&task_project, offset, kind, &query) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |view, cx| {
                view.auditing = false;
                if view.project.as_ref() != Some(&project) {
                    cx.notify();
                    return;
                }
                match result {
                    Ok(report)
                        if prior_snapshot.as_ref().is_some_and(|previous| {
                            report["snapshot_sha256"].as_str() != Some(previous)
                        }) =>
                    {
                        view.report = None;
                        view.component_offset = 0;
                        view.error = Some(
                            "El proyecto cambió entre páginas; vuelve a ejecutar la auditoría."
                                .into(),
                        );
                    }
                    Ok(report) => {
                        view.report = Some(report);
                        view.report_path = None;
                        view.component_offset = offset;
                        view.selected_component = None;
                        if !stay_in_components {
                            view.page = 0;
                        }
                    }
                    Err(e) => {
                        if stay_in_components {
                            view.report = None;
                            view.selected_component = None;
                        }
                        view.error = Some(e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn label(text: impl Into<gpui::SharedString>, color: u32) -> gpui::Div {
        div().text_color(rgb(color)).child(text.into())
    }
    fn button(&self, id: usize, title: &'static str, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id(id)
            .px_4()
            .py_3()
            .rounded_md()
            .cursor_pointer()
            .bg(rgb(if self.page == id { 0x2c2848 } else { 0x151827 }))
            .text_color(rgb(if self.page == id { 0xd4c1ff } else { 0xa0a4bb }))
            .child(title)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.page = id;
                cx.notify();
            }))
    }
    fn metric(title: &'static str, value: String, detail: &'static str) -> gpui::Div {
        div()
            .flex_1()
            .p_4()
            .rounded_lg()
            .bg(rgb(0x1b1f30))
            .border_1()
            .border_color(rgb(0x30354a))
            .child(Self::label(title, 0x9ba3be).text_sm())
            .child(Self::label(value, 0xf4f0ff).text_3xl().pt_2())
            .child(Self::label(detail, 0x8993ac).text_sm().pt_2())
    }
}
impl Render for Dashboard {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let report = self.report.as_ref();
        let units = report
            .and_then(|r| r["units"].as_array())
            .cloned()
            .unwrap_or_default();
        let indexed = report
            .and_then(|r| r["coverage"]["indexed_files"].as_u64())
            .unwrap_or(0);
        let signals: u64 = units
            .iter()
            .map(|u| u["signals_total"].as_u64().unwrap_or(0))
            .sum();
        let matches: u64 = units
            .iter()
            .map(|u| u["similar_candidates_total"].as_u64().unwrap_or(0))
            .sum();
        let mut content = div().flex().flex_col().gap_4();
        let project_title = self
            .project
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Ningún proyecto seleccionado".into());
        content = content
            .child(Self::label(project_title, 0x9ba3be).text_sm())
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        div()
                            .id("choose-project")
                            .px_4()
                            .py_3()
                            .rounded_md()
                            .bg(rgb(0x30354a))
                            .cursor_pointer()
                            .child("Seleccionar proyecto")
                            .on_click(cx.listener(|this, _, _, cx| this.choose_project(cx))),
                    )
                    .child(
                        div()
                            .id("run-audit")
                            .px_4()
                            .py_3()
                            .rounded_md()
                            .bg(rgb(0x6551a4))
                            .cursor_pointer()
                            .child(if self.auditing {
                                "Analizando…"
                            } else {
                                "Analizar proyecto"
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.run_audit(0, false, cx))),
                    ),
            );
        if let Some(error) = &self.error {
            content = content.child(
                div()
                    .p_4()
                    .rounded_md()
                    .bg(rgb(0x492b3c))
                    .text_color(rgb(0xffd4dc))
                    .child(error.clone()),
            );
        }
        if self.report.is_none() {
            content = content
                .child(Self::label("No hay datos para visualizar", 0xf4f0ff).text_2xl())
                .child(Self::label(
                    "Genera un informe de auditoría y selecciónalo para visualizarlo.",
                    0x9ba3be,
                ));
        } else if self.page == 0 {
            content = content
                .child(Self::label("Panorama del proyecto", 0xf4f0ff).text_2xl())
                .child(Self::label(
                    "Una vista del código, organizada para una revisión con contexto.",
                    0x9ba3be,
                ))
                .child(
                    div()
                        .flex()
                        .gap_3()
                        .child(Self::metric(
                            "ARCHIVOS INDEXADOS",
                            indexed.to_string(),
                            "Kotlin y Gradle Kotlin",
                        ))
                        .child(Self::metric(
                            "MÓDULOS MOSTRADOS",
                            units.len().to_string(),
                            "Unidades en este informe",
                        ))
                        .child(Self::metric(
                            "SEÑALES",
                            signals.to_string(),
                            "Candidatos por investigar",
                        ))
                        .child(Self::metric(
                            "SIMILITUDES",
                            matches.to_string(),
                            "No son duplicados confirmados",
                        )),
                );
        } else if self.page == 1 {
            content = content
                .child(Self::label("Arquitectura por módulo", 0xf4f0ff).text_2xl())
                .child(Self::label(
                    "Archivos y señales detectadas por Heimdall. El grafo Gradle es parcial.",
                    0x9ba3be,
                ));
            let max_count = units
                .iter()
                .filter_map(|u| u["file_count"].as_u64())
                .max()
                .unwrap_or(1)
                .max(1);
            for u in &units {
                let name = u["module"].as_str().unwrap_or("sin nombre");
                let count = u["file_count"].as_u64().unwrap_or(0);
                let n = u["signals_total"].as_u64().unwrap_or(0);
                content = content.child(
                    div()
                        .p_3()
                        .rounded_md()
                        .bg(rgb(0x1b1f30))
                        .child(Self::label(name.to_owned(), 0xe8e3fa))
                        .child(
                            div()
                                .mt_2()
                                .h(px(5.))
                                .w(px(280.))
                                .rounded_md()
                                .bg(rgb(0x30354a))
                                .child(
                                    div()
                                        .h_full()
                                        .w(px((count as f32 / max_count as f32) * 280.))
                                        .rounded_md()
                                        .bg(rgb(0xa98bff)),
                                ),
                        )
                        .child(
                            Self::label(format!("{count} archivos  ·  {n} señales"), 0x929bb4)
                                .text_sm(),
                        ),
                );
            }
        } else if self.page == 2 {
            let components = report
                .and_then(|r| r["components"].as_array())
                .cloned()
                .unwrap_or_default();
            let total = report.and_then(|r| r["components_total"].as_u64());
            content = content.child(Self::label("Componentes y pantallas", 0xf4f0ff).text_2xl());
            if let Some(total) = total {
                content = content.child(div().flex().gap_2().child(div().flex_1().child(TextInput::new(&self.search_input))).child(div().id("search-components").px_4().py_2().rounded_md().bg(rgb(0x6551a4)).cursor_pointer().child("Buscar").on_click(cx.listener(|this,_,_,cx| {
                    if this.auditing { return; }
                    if this.project.is_none() { this.error=Some("Selecciona un proyecto para buscar en todo el catálogo.".into()); cx.notify(); return; }
                    this.active_query=this.search_input.read(cx).value().to_string().trim().to_owned();
                    this.selected_component=None;
                    this.run_audit(0,true,cx);
                }))));
                if !self.active_query.is_empty() {
                    content = content.child(
                        Self::label(format!("Búsqueda activa: {}", self.active_query), 0x9ba3be)
                            .text_sm(),
                    );
                }
                if self.project.is_none() {
                    content = content.child(
                        Self::label(
                            "Informe importado: el filtro por tipo solo se aplica a esta página.",
                            0x9ba3be,
                        )
                        .text_sm(),
                    );
                }
                content = content.child(Self::label(
                    format!(
                        "{} de {} declaraciones coincidentes · clasificación por nombre",
                        components.len(),
                        total
                    ),
                    0x9ba3be,
                ));
                let mut filters = div().flex().gap_2();
                for (id, label) in [
                    (0, "Todos"),
                    (1, "Componentes"),
                    (2, "Screens"),
                    (3, "Roots"),
                    (4, "Previews"),
                ] {
                    filters = filters.child(
                        div()
                            .id(("filter", id))
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgb(if self.component_filter == id {
                                0x6551a4
                            } else {
                                0x252a3d
                            }))
                            .child(label)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.auditing {
                                    return;
                                }
                                this.component_filter = id;
                                this.selected_component = None;
                                if this.project.is_some() {
                                    this.run_audit(0, true, cx);
                                } else {
                                    cx.notify();
                                }
                            })),
                    );
                }
                content = content.child(filters);
                if let Some(item) = &self.selected_component {
                    content = content.child(component_detail(item));
                }
                let mut shown = 0;
                for (index, item) in components.iter().enumerate() {
                    let kind = item["kind"].as_str().unwrap_or("component");
                    if self.component_filter != 0
                        && kind
                            != match self.component_filter {
                                1 => "component",
                                2 => "screen",
                                3 => "root",
                                _ => "preview",
                            }
                    {
                        continue;
                    }
                    shown += 1;
                    let name = item["name"].as_str().unwrap_or("sin nombre");
                    let path = item["path"].as_str().unwrap_or("desconocido");
                    let line = item["line"].as_u64().unwrap_or(0);
                    let module = item["module"].as_str().unwrap_or("");
                    content = content.child(
                        div()
                            .id(("component", index))
                            .p_3()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgb(0x1b1f30))
                            .on_click(cx.listener({
                                let selected = item.clone();
                                move |this, _, _, cx| {
                                    this.selected_component = Some(selected.clone());
                                    cx.notify();
                                }
                            }))
                            .child(Self::label(format!("{}  ·  {}", name, kind), 0xe8e3fa))
                            .child(
                                Self::label(format!("{}  ·  {}:{}", module, path, line), 0x929bb4)
                                    .text_sm(),
                            ),
                    );
                }
                if shown == 0 {
                    content = content.child(Self::label(
                        "No hay coincidencias en esta página del informe.",
                        0x9ba3be,
                    ));
                }
                if self.project.is_some() {
                    let prev = self.component_offset.saturating_sub(100);
                    let next = report
                        .and_then(|r| r["components_next_offset"].as_u64())
                        .map(|n| n as usize);
                    let mut paging = div().flex().gap_3();
                    if self.component_offset > 0 {
                        paging = paging.child(
                            div()
                                .id("prev-page")
                                .px_3()
                                .py_2()
                                .rounded_md()
                                .bg(rgb(0x30354a))
                                .cursor_pointer()
                                .child("Anterior")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.run_audit(prev, true, cx)
                                })),
                        );
                    }
                    if let Some(next) = next {
                        paging = paging.child(
                            div()
                                .id("next-page")
                                .px_3()
                                .py_2()
                                .rounded_md()
                                .bg(rgb(0x30354a))
                                .cursor_pointer()
                                .child("Siguiente")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.run_audit(next, true, cx)
                                })),
                        );
                    }
                    content = content.child(paging);
                }
                if self.project.is_none()
                    && report.is_some_and(|r| !r["components_next_offset"].is_null())
                {
                    content=content.child(Self::label("Hay más resultados. Genera otra página con --offset o aumenta --limit hasta 100.",0x9ba3be).text_sm());
                }
            } else {
                content=content.child(Self::label("Este informe no incluye el catálogo; genera uno nuevo con la versión actual de Heimdall.",0x9ba3be));
            }
        } else {
            let (title,description)=match self.page {2=>("Componentes y pantallas","El índice actual todavía no proporciona un catálogo completo de pantallas y componentes."),3=>("Agentes y revisión","La selección y ejecución de agentes aún requiere integrar un proveedor externo."),4=>("Proyectos y memoria","La gestión de proyectos y memorias separadas aún no está conectada."),_=>("Inyección de dependencias","El grafo de DI todavía no se extrae del código; no hay datos para mostrar.")};
            content = content
                .child(Self::label(title, 0xf4f0ff).text_2xl())
                .child(
                    div()
                        .p_4()
                        .rounded_md()
                        .bg(rgb(0x1b1f30))
                        .text_color(rgb(0xabb2c9))
                        .child(description),
                );
        }
        content = content.child(
            div()
                .flex()
                .gap_3()
                .child(
                    div()
                        .id("open-report")
                        .px_4()
                        .py_3()
                        .rounded_md()
                        .bg(rgb(0x6551a4))
                        .text_color(rgb(0xffffff))
                        .cursor_pointer()
                        .child("Abrir informe")
                        .on_click(cx.listener(|this, _, _, cx| this.choose_report(cx))),
                )
                .child(
                    div()
                        .id("reload-report")
                        .px_4()
                        .py_3()
                        .rounded_md()
                        .bg(rgb(0x30354a))
                        .text_color(rgb(0xffffff))
                        .cursor_pointer()
                        .child("Recargar")
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(path) = this.report_path.clone() {
                                this.load(path);
                                cx.notify();
                            }
                        })),
                ),
        );
        let nav = div()
            .w(px(224.))
            .h_full()
            .p_4()
            .bg(rgb(0x121524))
            .flex()
            .flex_col()
            .gap_2()
            .child(Self::label("◈  HEIMDALL", 0xe3d6ff).text_xl().pb_4())
            .child(self.button(0, "Panorama", cx))
            .child(self.button(1, "Arquitectura", cx))
            .child(self.button(2, "Componentes", cx))
            .child(self.button(5, "Dependencias", cx))
            .child(self.button(3, "Agentes", cx))
            .child(self.button(4, "Proyectos y memoria", cx));
        div()
            .size_full()
            .flex()
            .bg(rgb(0x101320))
            .text_color(rgb(0xf4f0ff))
            .child(nav)
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .id("content")
                    .overflow_y_scroll()
                    .p_6()
                    .child(content),
            )
    }
}
fn component_detail(item: &Value) -> gpui::Div {
    let title = item["name"].as_str().unwrap_or("Componente");
    let header = item["header"]
        .as_str()
        .unwrap_or("Firma no disponible; genera un informe nuevo.");
    let visibility = item["visibility"].as_str().unwrap_or("No explícita");
    let source_set = item["source_set"].as_str().unwrap_or("No identificado");
    let mut detail = div()
        .p_4()
        .rounded_md()
        .bg(rgb(0x252a3d))
        .child(Dashboard::label(format!("Detalle · {title}"), 0xe8e3fa).text_lg())
        .child(
            Dashboard::label(
                format!("Visibilidad declarada: {visibility} · Source set: {source_set}"),
                0xaeb8d0,
            )
            .text_sm(),
        )
        .child(Dashboard::label(header.to_owned(), 0xe8e3fa).text_sm());
    if let Some(total) = item["usage_matches_total"].as_u64() {
        detail = detail.child(
            Dashboard::label(
                format!("{total} llamadas directas con el mismo nombre · hasta 10 mostradas"),
                0xaeb8d0,
            )
            .text_sm(),
        );
        if let Some(uses) = item["usage_matches"].as_array() {
            for usage in uses {
                let path = usage["path"].as_str().unwrap_or("?");
                let line = usage["line"].as_u64().unwrap_or(0);
                detail =
                    detail.child(Dashboard::label(format!("{path}:{line}"), 0xe8e3fa).text_sm());
            }
        }
        detail=detail.child(Dashboard::label("Coincidencias sintácticas: pueden referirse a otro símbolo y omitir aliases o llamadas con receptor.",0x9ba3be).text_sm());
    } else {
        detail = detail.child(
            Dashboard::label("Usos no disponibles; genera un informe nuevo.", 0x9ba3be).text_sm(),
        );
    }
    detail
}
fn read_report(path: &Path) -> Result<Value, String> {
    let contents =
        fs::read_to_string(path).map_err(|error| format!("No se pudo leer el informe: {error}"))?;
    if contents.trim().is_empty() {
        return Err("El informe está vacío. Es posible que la auditoría no haya terminado o se haya interrumpido. Genera el archivo de nuevo y pulsa Recargar.".into());
    }
    let value: Value = serde_json::from_str(&contents)
        .map_err(|error| format!("El informe JSON está incompleto o no es válido: {error}"))?;
    if !value["units"].is_array() || !value["coverage"]["indexed_files"].is_number() {
        return Err("El archivo no es un informe de auditoría compatible.".into());
    }
    Ok(value)
}
fn main() {
    let arg = env::args_os().nth(1).map(PathBuf::from);
    let (report, error) = match arg.as_deref() {
        Some(path) => match read_report(path) {
            Ok(value) => (Some(value), None),
            Err(error) => (None, Some(error)),
        },
        None => (None, None),
    };
    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1180.), px(760.)), cx);
        gpui_component::init(cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                let search_input = cx.new(|cx| {
                    InputState::new(window, cx).placeholder("Buscar por nombre, módulo o ruta")
                });
                let view = cx.new(|_| Dashboard {
                    report,
                    error,
                    page: 0,
                    component_filter: 0,
                    search_input,
                    active_query: String::new(),
                    selected_component: None,
                    report_path: arg,
                    project: None,
                    auditing: false,
                    component_offset: 0,
                });
                cx.new(|cx| Root::new(view.into(), window, cx))
            },
        )
        .expect("No se pudo abrir la ventana");
        cx.activate(true);
    });
}
