use yew::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::window;
use serde::{Serialize, Deserialize};
use crate::services::api::{get_mock_topology, TopologyData};

#[function_component(Topology)]
pub fn topology() -> Html {
    let container_ref = use_node_ref();
    let data = get_mock_topology();

    {
        let container_ref = container_ref.clone();
        let data = data.clone();
        use_effect_with_deps(move |_| {
            if let Some(container) = container_ref.cast::<web_sys::HtmlElement>() {
                render_sankey(&container, &data);
            }
            || {}
        }, ());
    }

    let stats = calculate_stats(&data);

    html! {
        <div class="topology-page">
            <div class="page-header">
                <h1>{"数据流拓扑"}</h1>
                <div class="page-subtitle">
                    {"实时展示数据从设备采集到存储的完整流向"}
                </div>
            </div>

            <div class="stats-grid">
                <div class="stat-card stat-card-blue">
                    <div class="stat-icon">{"📡"}</div>
                    <div class="stat-content">
                        <div class="stat-value">{stats.device_count}</div>
                        <div class="stat-label">{"设备节点"}</div>
                    </div>
                </div>
                <div class="stat-card stat-card-green">
                    <div class="stat-icon">{"🔌"}</div>
                    <div class="stat-content">
                        <div class="stat-value">{stats.protocol_count}</div>
                        <div class="stat-label">{"协议接入"}</div>
                    </div>
                </div>
                <div class="stat-card stat-card-purple">
                    <div class="stat-icon">{"⚙"}</div>
                    <div class="stat-content">
                        <div class="stat-value">{stats.agg_count}</div>
                        <div class="stat-label">{"聚合窗口"}</div>
                    </div>
                </div>
                <div class="stat-card stat-card-orange">
                    <div class="stat-icon">{"💾"}</div>
                    <div class="stat-content">
                        <div class="stat-value">{stats.storage_count}</div>
                        <div class="stat-label">{"数据存储"}</div>
                    </div>
                </div>
            </div>

            <div class="panel">
                <div class="panel-header">
                    <h3>{"数据流桑基图"}</h3>
                    <div class="panel-subtitle">{"设备 → 协议 → 清洗 → 聚合 → 存储"}</div>
                </div>
                <div class="panel-body">
                    <div ref={container_ref} class="sankey-container"></div>
                </div>
            </div>

            <div class="legend-panel">
                <h3>{"图例说明"}</h3>
                <div class="legend-items">
                    <div class="legend-item">
                        <span class="legend-color" style="background: #58a6ff;"></span>
                        <span>{"设备层 - 数据采集源"}</span>
                    </div>
                    <div class="legend-item">
                        <span class="legend-color" style="background: #3fb950;"></span>
                        <span>{"协议层 - Modbus/OPC-UA/MQTT"}</span>
                    </div>
                    <div class="legend-item">
                        <span class="legend-color" style="background: #d29922;"></span>
                        <span>{"处理层 - 清洗与聚合"}</span>
                    </div>
                    <div class="legend-item">
                        <span class="legend-color" style="background: #f85149;"></span>
                        <span>{"存储层 - 时序数据库"}</span>
                    </div>
                </div>
            </div>

            <style>
                {r#"
                .topology-page {
                    padding: 24px;
                }

                .page-header {
                    margin-bottom: 24px;
                }

                .page-header h1 {
                    font-size: 24px;
                    font-weight: 600;
                    color: #f0f6fc;
                    margin-bottom: 4px;
                }

                .page-subtitle {
                    color: #8b949e;
                    font-size: 14px;
                }

                .stats-grid {
                    display: grid;
                    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
                    gap: 16px;
                    margin-bottom: 24px;
                }

                .stat-card {
                    background: linear-gradient(135deg, #161b22 0%, #0d1117 100%);
                    border: 1px solid #30363d;
                    border-radius: 12px;
                    padding: 16px;
                    display: flex;
                    align-items: center;
                    gap: 12px;
                    transition: transform 0.2s ease, box-shadow 0.2s ease;
                }

                .stat-card:hover {
                    transform: translateY(-2px);
                    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.4);
                }

                .stat-icon {
                    font-size: 28px;
                    width: 48px;
                    height: 48px;
                    display: flex;
                    align-items: center;
                    justify-content: center;
                    border-radius: 10px;
                    background: rgba(255, 255, 255, 0.05);
                }

                .stat-content {
                    flex: 1;
                }

                .stat-value {
                    font-size: 24px;
                    font-weight: 700;
                    color: #f0f6fc;
                    margin-bottom: 2px;
                }

                .stat-label {
                    font-size: 12px;
                    color: #8b949e;
                }

                .stat-card-blue { border-left: 4px solid #58a6ff; }
                .stat-card-green { border-left: 4px solid #3fb950; }
                .stat-card-purple { border-left: 4px solid #a371f7; }
                .stat-card-orange { border-left: 4px solid #f0883e; }

                .panel {
                    background: linear-gradient(180deg, #161b22 0%, #0d1117 100%);
                    border: 1px solid #30363d;
                    border-radius: 12px;
                    overflow: hidden;
                    margin-bottom: 24px;
                }

                .panel-header {
                    padding: 16px 20px;
                    border-bottom: 1px solid #30363d;
                }

                .panel-header h3 {
                    font-size: 16px;
                    font-weight: 600;
                    color: #f0f6fc;
                    margin: 0 0 4px 0;
                }

                .panel-subtitle {
                    font-size: 13px;
                    color: #8b949e;
                }

                .panel-body {
                    padding: 20px;
                }

                .sankey-container {
                    width: 100%;
                    height: 500px;
                    position: relative;
                }

                .sankey-container svg {
                    width: 100%;
                    height: 100%;
                }

                .node rect {
                    cursor: pointer;
                    transition: opacity 0.2s;
                }

                .node rect:hover {
                    opacity: 0.8;
                }

                .node text {
                    pointer-events: none;
                    font-size: 12px;
                    fill: #c9d1d9;
                }

                .link {
                    fill: none;
                    stroke-opacity: 0.4;
                    transition: stroke-opacity 0.2s;
                }

                .link:hover {
                    stroke-opacity: 0.7;
                }

                .legend-panel {
                    background: linear-gradient(180deg, #161b22 0%, #0d1117 100%);
                    border: 1px solid #30363d;
                    border-radius: 12px;
                    padding: 20px;
                }

                .legend-panel h3 {
                    font-size: 15px;
                    font-weight: 600;
                    color: #f0f6fc;
                    margin-bottom: 12px;
                }

                .legend-items {
                    display: flex;
                    flex-wrap: wrap;
                    gap: 20px;
                }

                .legend-item {
                    display: flex;
                    align-items: center;
                    gap: 8px;
                    font-size: 13px;
                    color: #c9d1d9;
                }

                .legend-color {
                    width: 16px;
                    height: 16px;
                    border-radius: 4px;
                }

                @media (max-width: 768px) {
                    .topology-page {
                        padding: 16px;
                    }
                    .stats-grid {
                        grid-template-columns: repeat(2, 1fr);
                    }
                    .sankey-container {
                        height: 350px;
                    }
                }
                "#}
            </style>
        </div>
    }
}

#[derive(Debug, Clone)]
struct TopologyStats {
    device_count: usize,
    protocol_count: usize,
    agg_count: usize,
    storage_count: usize,
}

fn calculate_stats(data: &TopologyData) -> TopologyStats {
    let mut devices = std::collections::HashSet::new();
    let mut protocols = std::collections::HashSet::new();
    let mut aggs = std::collections::HashSet::new();
    let mut storages = std::collections::HashSet::new();

    for node in &data.nodes {
        match node.category.as_str() {
            "device" => { devices.insert(node.name.clone()); }
            "protocol" => { protocols.insert(node.name.clone()); }
            "aggregator" => { aggs.insert(node.name.clone()); }
            "storage" => { storages.insert(node.name.clone()); }
            _ => {}
        }
    }

    TopologyStats {
        device_count: devices.len(),
        protocol_count: protocols.len(),
        agg_count: aggs.len(),
        storage_count: storages.len(),
    }
}

fn render_sankey(container: &web_sys::HtmlElement, data: &TopologyData) {
    let window = match window() {
        Some(w) => w,
        None => return,
    };

    let d3 = match js_sys::Reflect::get(&window, &"d3".into()) {
        Ok(d) if !d.is_undefined() => d,
        _ => {
            web_sys::console::log_1(&"D3.js not loaded".into());
            return;
        }
    };

    let sankey = match js_sys::Reflect::get(&d3, &"sankey".into()) {
        Ok(s) if !s.is_undefined() => s,
        _ => {
            let d3_sankey = js_sys::Reflect::get(&window, &"d3Sankey".into());
            match d3_sankey {
                Ok(s) if !s.is_undefined() => s,
                _ => {
                    web_sys::console::log_1(&"d3-sankey not loaded".into());
                    return;
                }
            }
        }
    };

    let width = container.client_width() as f64;
    let height = container.client_height() as f64;

    if width <= 0.0 || height <= 0.0 {
        return;
    }

    let data_json = match serde_json::to_string(data) {
        Ok(s) => s,
        Err(_) => return,
    };

    let js_data = match js_sys::JSON::parse(&data_json) {
        Ok(d) => d,
        Err(_) => return,
    };

    let svg = js_sys::Reflect::get(&d3, &"select".into())
        .and_then(|select| {
            let select_fn = select.dyn_ref::<js_sys::Function>().unwrap();
            select_fn.call1(&d3, &container.into())
        })
        .unwrap_or(js_sys::Object::new().into());

    let _ = js_sys::Reflect::set(&svg, &"html".into(), &"".into());
    let _ = js_sys::Reflect::set(&svg, &"attr".into(), &"width".into());
    let _ = js_sys::Reflect::set(&svg, &"attr".into(), &"height".into());

    let nodes_js = js_sys::Reflect::get(&js_data, &"nodes".into()).unwrap_or_default();
    let links_js = js_sys::Reflect::get(&js_data, &"links".into()).unwrap_or_default();

    web_sys::console::log_2(&"Rendering sankey with nodes: ".into(), &nodes_js);
    web_sys::console::log_2(&"Rendering sankey with links: ".into(), &links_js);

    let color_map = js_sys::Map::new();
    color_map.set(&"device".into(), &"#58a6ff".into());
    color_map.set(&"protocol".into(), &"#3fb950".into());
    color_map.set(&"cleaner".into(), &"#d29922".into());
    color_map.set(&"aggregator".into(), &"#a371f7".into());
    color_map.set(&"storage".into(), &"#f85149".into());

    render_sankey_simple(container, data, width, height);
}

fn render_sankey_simple(container: &web_sys::HtmlElement, data: &TopologyData, width: f64, height: f64) {
    use web_sys::{SvgElement, SvgSvgElement, SvgRectElement, SvgTextElement, SvgPathElement};

    let document = web_sys::window().unwrap().document().unwrap();

    let _ = container.set_inner_html("");

    let svg = document.create_element_ns(Some("http://www.w3.org/2000/svg"), "svg").unwrap();
    let svg_svg = svg.dyn_ref::<SvgSvgElement>().unwrap();
    svg_svg.set_attribute("width", &width.to_string()).unwrap();
    svg_svg.set_attribute("height", &height.to_string()).unwrap();
    svg_svg.set_attribute("viewBox", &format!("0 0 {} {}", width, height)).unwrap();

    let categories: Vec<&str> = vec!["device", "protocol", "cleaner", "aggregator", "storage"];
    let column_count = categories.len();
    let column_width = width / (column_count as f64 + 1.0);
    let node_height = 24.0;
    let node_gap = 8.0;

    let mut nodes_by_column: std::collections::HashMap<String, Vec<usize>> = std::collections::HashMap::new();
    for (i, node) in data.nodes.iter().enumerate() {
        nodes_by_column
            .entry(node.category.clone())
            .or_default()
            .push(i);
    }

    let mut node_positions: Vec<(f64, f64, f64)> = Vec::new();
    for cat in &categories {
        let cat_str = cat.to_string();
        let nodes_idx = nodes_by_column.get(&cat_str).unwrap_or(&vec![]);
        let total_height = (nodes_idx.len() as f64) * node_height + (nodes_idx.len().saturating_sub(1) as f64) * node_gap;
        let start_y = (height - total_height) / 2.0;

        for (j, idx) in nodes_idx.iter().enumerate() {
            let col_idx = categories.iter().position(|c| c == cat).unwrap_or(0);
            let x = column_width * (col_idx as f64 + 1.0) - node_height;
            let y = start_y + (j as f64) * (node_height + node_gap);
            node_positions.push((x, y, node_height));
        }
    }

    let color_map = [
        ("device", "#58a6ff"),
        ("protocol", "#3fb950"),
        ("cleaner", "#d29922"),
        ("aggregator", "#a371f7"),
        ("storage", "#f85149"),
    ].iter().cloned().collect::<std::collections::HashMap<_, _>>();

    let links_group = document.create_element_ns(Some("http://www.w3.org/2000/svg"), "g").unwrap();

    for link in &data.links {
        let source_idx = link.source;
        let target_idx = link.target;
        let value = link.value as f64;

        if source_idx >= node_positions.len() || target_idx >= node_positions.len() {
            continue;
        }

        let (sx, sy, sh) = node_positions[source_idx];
        let (tx, ty, th) = node_positions[target_idx];

        let source_color = color_map.get(data.nodes[source_idx].category.as_str()).copied().unwrap_or("#6e7681");

        let path = document.create_element_ns(Some("http://www.w3.org/2000/svg"), "path").unwrap();
        let path_el = path.dyn_ref::<SvgPathElement>().unwrap();

        let sx2 = sx + node_height;
        let tx2 = tx;
        let sy_mid = sy + sh / 2.0;
        let ty_mid = ty + th / 2.0;

        let control_offset = (tx2 - sx2) * 0.5;
        let d = format!(
            "M {},{} C {},{} {},{} {},{}",
            sx2, sy_mid,
            sx2 + control_offset, sy_mid,
            tx2 - control_offset, ty_mid,
            tx2, ty_mid
        );

        path_el.set_attribute("d", &d).unwrap();
        path_el.set_attribute("fill", "none").unwrap();
        path_el.set_attribute("stroke", source_color).unwrap();
        path_el.set_attribute("stroke-width", &(value.min(20.0).max(2.0)).to_string()).unwrap();
        path_el.set_attribute("stroke-opacity", "0.4").unwrap();
        path_el.set_attribute("class", "link").unwrap();

        links_group.append_child(&path).unwrap();
    }

    svg.append_child(&links_group).unwrap();

    let nodes_group = document.create_element_ns(Some("http://www.w3.org/2000/svg"), "g").unwrap();

    for (i, node) in data.nodes.iter().enumerate() {
        if i >= node_positions.len() {
            continue;
        }

        let (x, y, h) = node_positions[i];
        let color = color_map.get(node.category.as_str()).copied().unwrap_or("#6e7681");

        let rect = document.create_element_ns(Some("http://www.w3.org/2000/svg"), "rect").unwrap();
        let rect_el = rect.dyn_ref::<SvgRectElement>().unwrap();
        rect_el.set_attribute("x", &x.to_string()).unwrap();
        rect_el.set_attribute("y", &y.to_string()).unwrap();
        rect_el.set_attribute("width", &node_height.to_string()).unwrap();
        rect_el.set_attribute("height", &h.to_string()).unwrap();
        rect_el.set_attribute("fill", color).unwrap();
        rect_el.set_attribute("rx", "4").unwrap();

        let text = document.create_element_ns(Some("http://www.w3.org/2000/svg"), "text").unwrap();
        let text_el = text.dyn_ref::<SvgTextElement>().unwrap();
        text_el.set_text_content(Some(&node.name));
        text_el.set_attribute("x", &(x + node_height + 8.0).to_string()).unwrap();
        text_el.set_attribute("y", &(y + h / 2.0 + 4.0).to_string()).unwrap();
        text_el.set_attribute("font-size", "12px").unwrap();
        text_el.set_attribute("fill", "#c9d1d9").unwrap();

        let is_left = node.category == "device";
        if !is_left {
            text_el.set_attribute("text-anchor", "end").unwrap();
            text_el.set_attribute("x", &(x - 8.0).to_string()).unwrap();
        }

        nodes_group.append_child(&rect).unwrap();
        nodes_group.append_child(&text).unwrap();
    }

    svg.append_child(&nodes_group).unwrap();

    container.append_child(&svg).unwrap();
}
