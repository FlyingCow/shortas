//! Read tools over `tools/call`, against [`World`].

use serde_json::{json, Value};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::test_world::{World, BUCKET, ME};

async fn server() -> MockServer {
    MockServer::start().await
}

fn ids(list: &Value, key: &str) -> Vec<String> {
    list[key].as_array().unwrap().iter().map(|v| v["id"].as_str().unwrap().to_string()).collect()
}

// 5.1 -----------------------------------------------------------------------

#[tokio::test]
async fn list_workspaces_shows_only_mine() {
    let world = World::default();
    let server = server().await;
    let body = world.service(&server).await.call("list_workspaces", json!({})).await.ok();

    let mut got = ids(&body, "workspaces");
    got.sort();
    let mut want = vec![world.personal.id.to_string(), world.team.id.to_string()];
    want.sort();
    assert_eq!(got, want, "{body}");
    assert_eq!(body["personal_workspace_id"], world.personal.id.to_string());
    let team = body["workspaces"].as_array().unwrap().iter().find(|w| w["id"] == world.team.id.to_string()).unwrap();
    assert_eq!(team["role"], "Member");
    assert_eq!(team["personal"], false);
}

#[tokio::test]
async fn list_domains_shows_usable_domains_of_the_workspace_owner() {
    let world = World::default();
    let server = server().await;
    let mcp = world.service(&server).await;

    let mine = mcp.call("list_domains", json!({})).await.ok();
    let mut got = ids(&mine, "domains");
    got.sort();
    let mut want = vec![world.my_domain.id.to_string(), world.shared_domain.id.to_string()];
    want.sort();
    assert_eq!(got, want, "verified own and shared domains only: {mine}");

    let team = mcp.call("list_domains", json!({ "workspace_id": world.team.id })).await.ok();
    let mut got = ids(&team, "domains");
    got.sort();
    let mut want = vec![world.boss_domain.id.to_string(), world.shared_domain.id.to_string()];
    want.sort();
    assert_eq!(got, want, "the team owner's domains: {team}");

    let code = mcp.call("list_domains", json!({ "workspace_id": world.other.id })).await.code();
    assert_eq!(code, "FORBIDDEN");
}

// 5.2 -----------------------------------------------------------------------

#[tokio::test]
async fn search_links_defaults_to_the_personal_workspace() {
    let world = World::default();
    let server = server().await;
    let body = world.service(&server).await.call("search_links", json!({})).await.ok();
    let links = body["links"].as_array().unwrap();
    assert_eq!(links.len(), 1, "{body}");
    assert_eq!(links[0]["id"], world.my_link.id.to_string());
    assert_eq!(links[0]["short_url"], "https://go.me.test/spring");
    assert_eq!(links[0]["tags"], json!(["campaign"]));
    assert_eq!(links[0]["status"], "active");
}

#[tokio::test]
async fn search_links_in_a_shared_workspace_includes_other_members_links() {
    let world = World::default();
    let server = server().await;
    let mcp = world.service(&server).await;
    let body = mcp.call("search_links", json!({ "workspace_id": world.team.id, "query": "boss.test" })).await.ok();
    assert_eq!(ids(&body, "links"), vec![world.team_link.id.to_string()], "{body}");

    let none = mcp.call("search_links", json!({ "workspace_id": world.team.id, "query": "nothing-like-this" })).await.ok();
    assert_eq!(none["links"], json!([]));
    assert_eq!(none["next_page"], Value::Null);
}

#[tokio::test]
async fn search_links_refuses_a_workspace_i_am_not_in() {
    let world = World::default();
    let server = server().await;
    let mcp = world.service(&server).await;
    assert_eq!(mcp.call("search_links", json!({ "workspace_id": world.other.id })).await.code(), "FORBIDDEN");
    assert_eq!(mcp.call("search_links", json!({ "status": "paused" })).await.code(), "VALIDATION_ERROR");
}

#[tokio::test]
async fn search_links_caps_pages_at_100() {
    let world = World::default();
    let server = server().await;
    let body = world.service(&server).await.call("search_links", json!({ "page_size": 500 })).await.ok();
    assert_eq!(body["page_size"], 100);
}

#[tokio::test]
async fn search_links_pages() {
    let world = World::default();
    for i in 0..3 {
        let mut extra = world.my_link.clone();
        extra.id = uuid::Uuid::new_v4();
        extra.link = format!("extra{i}");
        world.saved.lock().unwrap().insert(extra.id, extra);
    }
    let server = server().await;
    let mcp = world.service(&server).await;
    let first = mcp.call("search_links", json!({ "page_size": 3 })).await.ok();
    assert_eq!((first["total"].as_i64(), first["next_page"].as_i64()), (Some(4), Some(2)), "{first}");
    let second = mcp.call("search_links", json!({ "page_size": 3, "page": 2 })).await.ok();
    assert_eq!(second["links"].as_array().unwrap().len(), 1);
    assert_eq!(second["next_page"], Value::Null);
}

#[tokio::test]
async fn get_link_returns_details_and_hides_other_accounts_links() {
    let world = World::default();
    let server = server().await;
    let mcp = world.service(&server).await;

    let link = mcp.call("get_link", json!({ "link_id": world.team_link.id })).await.ok();
    assert_eq!(link["short_url"], "https://go.boss.test/launch");
    assert_eq!(link["destination"], "https://boss.test/launch");
    assert_eq!(link["suspended_by_plan"], false);

    let stranger = mcp.call("get_link", json!({ "link_id": world.stranger_link.id })).await.err();
    let missing = mcp.call("get_link", json!({ "link_id": uuid::Uuid::new_v4() })).await.err();
    assert_eq!(stranger["code"], "NOT_FOUND");
    assert_eq!(missing["code"], "NOT_FOUND", "same answer whether the link exists or not");
    assert!(!stranger.to_string().contains("secret"));
}

#[tokio::test]
async fn no_personal_workspace_yet_points_to_the_dashboard() {
    let world = World { set_up: false, ..Default::default() };
    let server = server().await;
    let body = world.service(&server).await.call("search_links", json!({})).await.err();
    assert!(body["message"].as_str().unwrap().contains("Open the Shortas dashboard"), "{body}");
}

// 5.3 -----------------------------------------------------------------------

async fn mock_stats(server: &MockServer, route_id: &str) {
    let day = |date: &str, total: i64| json!({ "date": date, "total_clicks": total, "unique_clicks": total / 2, "bot_clicks": 1, "human_clicks": total - 1, "unique_ips": total / 2 });
    Mock::given(method("GET")).and(path("/v1/stats/daily")).and(query_param("route_id", route_id))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([day("2026-11-30", 10), day("2026-12-01", 30)])))
        .mount(server).await;
    let geo: Vec<Value> = (0..12).map(|i| json!({ "continent": "EU", "country": format!("C{i:02}"), "location": null, "total_clicks": i, "unique_clicks": i, "unique_ips": i })).collect();
    Mock::given(method("GET")).and(path("/v1/stats/geographic"))
        .respond_with(ResponseTemplate::new(200).set_body_json(geo)).mount(server).await;
    Mock::given(method("GET")).and(path("/v1/stats/devices"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            { "device_family": "iPhone", "os_family": "iOS", "total_clicks": 25, "unique_clicks": 20 },
            { "device_family": "iPhone", "os_family": "iOS", "total_clicks": 5, "unique_clicks": 5 },
            { "device_family": null, "os_family": null, "total_clicks": 10, "unique_clicks": 10 }
        ]))).mount(server).await;
    Mock::given(method("GET")).and(path("/v1/stats/browsers"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            { "user_agent_family": "Safari", "user_agent_version": "17", "total_clicks": 40, "unique_clicks": 30 }
        ]))).mount(server).await;
}

#[tokio::test]
async fn get_link_stats_totals_series_and_top_tens() {
    let world = World::default();
    let server = server().await;
    let route_id = world.my_link.id.to_string();
    mock_stats(&server, &route_id).await;
    let body = world
        .service(&server).await
        .call("get_link_stats", json!({ "link_id": route_id, "from": "2026-11-30", "to": "2026-12-01" }))
        .await
        .ok();
    assert_eq!(body["total_clicks"], 40, "{body}");
    assert_eq!(body["daily"].as_array().unwrap().len(), 2);
    assert_eq!(body["top_countries"].as_array().unwrap().len(), 10);
    assert_eq!(body["top_countries"][0], json!({ "name": "C11", "clicks": 11 }));
    assert_eq!(body["top_devices"], json!([{ "name": "iPhone", "clicks": 30 }, { "name": "Unknown", "clicks": 10 }]));
    assert_eq!(body["top_browsers"][0]["name"], "Safari");
    assert_eq!(body["link"]["short_url"], "https://go.me.test/spring");
}

#[tokio::test]
async fn get_link_stats_defaults_to_the_last_30_days() {
    let world = World::default();
    let server = server().await;
    mock_stats(&server, &world.my_link.id.to_string()).await;
    let body = world.service(&server).await.call("get_link_stats", json!({ "link_id": world.my_link.id })).await.ok();
    let today = chrono::Utc::now().date_naive();
    assert_eq!(body["to"], today.to_string());
    assert_eq!(body["from"], (today - chrono::Duration::days(29)).to_string());
}

#[tokio::test]
async fn get_link_stats_over_the_click_limit_is_upgrade_required() {
    let mut world = World::default();
    world.plans.clicks_used = 12_000;
    let server = server().await;
    let body = world.service(&server).await.call("get_link_stats", json!({ "link_id": world.my_link.id })).await.err();
    assert_eq!(body["code"], "UPGRADE_REQUIRED");
    assert_eq!(body["entitlement"]["key"], "monthly_clicks");
    assert_eq!(body["entitlement"]["value"], 10_000);
    assert_eq!(body["entitlement"]["usage"], 12_000);
}

#[tokio::test]
async fn get_link_stats_hides_other_accounts_links() {
    let world = World::default();
    let server = server().await;
    let code = world.service(&server).await.call("get_link_stats", json!({ "link_id": world.stranger_link.id })).await.code();
    assert_eq!(code, "NOT_FOUND");
}

#[tokio::test]
async fn top_links_most_clicked_first() {
    let world = World::default();
    let server = server().await;
    let team_link = world.team_link.id.to_string();
    Mock::given(method("GET")).and(path("/v1/stats/route-performance")).and(query_param("workspace_id", world.team.id.to_string()))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            { "route_id": "a", "route_name": "small", "route_domain_name": "go.boss.test", "total_clicks": 3, "unique_visitors": 3, "bot_clicks": 0, "human_clicks": 3, "countries_reached": 1, "device_types": 1 },
            { "route_id": team_link, "route_name": null, "route_domain_name": null, "total_clicks": 90, "unique_visitors": 70, "bot_clicks": 2, "human_clicks": 88, "countries_reached": 4, "device_types": 2 }
        ])))
        .mount(&server).await;
    let body = world.service(&server).await.call("get_workspace_top_links", json!({ "workspace_id": world.team.id })).await.ok();
    assert_eq!(body["links"][0]["link_id"], world.team_link.id.to_string(), "{body}");
    assert_eq!(body["links"][0]["short_url"], "https://go.boss.test/launch", "from the route table");
    assert_eq!(body["links"][1]["clicks"], 3);
    assert_eq!(body["links"][1]["short_url"], "https://go.boss.test/small", "from the click store");
}

#[tokio::test]
async fn top_links_over_the_click_limit_is_upgrade_required() {
    let mut world = World::default();
    world.plans.clicks_used = 99_999;
    let server = server().await;
    let code = world.service(&server).await.call("get_workspace_top_links", json!({})).await.code();
    assert_eq!(code, "UPGRADE_REQUIRED");
}

// 5.4 -----------------------------------------------------------------------

#[tokio::test]
async fn conversion_summary_for_the_workspace() {
    let world = World::default();
    let server = server().await;
    let body = world.service(&server).await.call("get_conversion_summary", json!({ "workspace_id": world.team.id })).await.ok();
    assert_eq!(body["workspace_id"], world.team.id.to_string());
    assert_eq!(body["summary"]["current"]["conversions"], 0, "{body}");
}

#[tokio::test]
async fn conversion_summary_for_one_link_uses_its_workspace() {
    let world = World::default();
    let server = server().await;
    let body = world.service(&server).await.call("get_conversion_summary", json!({ "link_id": world.team_link.id })).await.ok();
    assert_eq!(body["workspace_id"], world.team.id.to_string(), "{body}");
    assert_eq!(body["conversions"], json!([]));
}

#[tokio::test]
async fn conversion_summary_without_the_entitlement_is_upgrade_required() {
    let mut world = World::default();
    world.plans.conversions = false;
    let server = server().await;
    let body = world.service(&server).await.call("get_conversion_summary", json!({})).await.err();
    assert_eq!(body["code"], "UPGRADE_REQUIRED");
    assert_eq!(body["entitlement"]["key"], "conversions");
}

// 5.5 -----------------------------------------------------------------------

#[tokio::test]
async fn plan_usage_includes_routes_and_clicks() {
    let world = World::default();
    let server = server().await;
    let body = world.service(&server).await.call("get_plan_usage", json!({})).await.ok();
    assert_eq!(body["plan"]["name"], "Free");
    assert_eq!(body["limits"]["routes"], json!({ "limit": 500, "used": 40, "suspended": 0 }));
    assert_eq!(body["limits"]["monthly_clicks"]["limit"], 10_000);
    assert_eq!(body["limits"]["monthly_clicks"]["used"], 1_200);
    assert_eq!(body["features"]["conversions"], true);
}

// 5.6 -----------------------------------------------------------------------

fn qr_key(world: &World) -> String {
    format!("/{BUCKET}/{ME}/{}/qr.svg", world.my_link.id)
}

#[tokio::test]
async fn qr_code_saved_returns_a_download_url() {
    let world = World::default();
    let server = server().await;
    Mock::given(method("HEAD")).and(path(qr_key(&world))).respond_with(ResponseTemplate::new(200)).mount(&server).await;
    let body = world.service(&server).await.call("get_qr_code", json!({ "link_id": world.my_link.id })).await.ok();
    assert_eq!(body["saved"], true);
    let url = body["url"].as_str().unwrap();
    assert!(url.starts_with("http://files.test/") && url.contains("qr.svg") && url.contains("X-Amz-Signature"), "{url}");
    assert!(body["expires_at"].is_string());
}

#[tokio::test]
async fn qr_code_not_saved_is_not_an_error() {
    let world = World::default();
    let server = server().await;
    Mock::given(method("HEAD")).and(path(qr_key(&world))).respond_with(ResponseTemplate::new(404)).mount(&server).await;
    let body = world.service(&server).await.call("get_qr_code", json!({ "link_id": world.my_link.id })).await.ok();
    assert_eq!(body["saved"], false);
    assert!(body.get("url").is_none());
    assert!(body["message"].as_str().unwrap().contains("dashboard"));
}

#[tokio::test]
async fn qr_code_of_another_accounts_link_is_not_found() {
    let world = World::default();
    let server = server().await;
    let body = world.service(&server).await.call("get_qr_code", json!({ "link_id": world.stranger_link.id })).await.err();
    assert_eq!(body["code"], "NOT_FOUND");
    assert!(body.get("url").is_none());
    assert!(server.received_requests().await.unwrap().is_empty(), "storage never asked");
}

// 5.7 -----------------------------------------------------------------------

#[tokio::test]
async fn read_tools_are_marked_read_only() {
    let world = World::default();
    let server = server().await;
    let tools = world.service(&server).await.tools().await;
    let read = [
        "list_workspaces", "list_domains", "search_links", "get_link", "get_link_stats",
        "get_workspace_top_links", "get_conversion_summary", "get_plan_usage", "get_qr_code",
    ];
    for name in read {
        let tool = tools.iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("{name} missing"));
        assert_eq!(tool["annotations"]["readOnlyHint"], true, "{name}");
        assert!(tool["inputSchema"].is_object(), "{name}");
    }
}
