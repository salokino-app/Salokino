use serde::Deserialize;
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[derive(Deserialize)]
struct Movie {
    title: String,
}

#[tokio::test]
async fn reads_a_movie_title_from_the_mock_metadata_api() -> Result<(), reqwest::Error> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/movies/42"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "title": "Big Buck Bunny" })),
        )
        .expect(1)
        .mount(&server)
        .await;

    let movie: Movie = reqwest::Client::builder()
        .no_proxy()
        .build()?
        .get(format!("{}/movies/42", server.uri()))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    assert_eq!(movie.title, "Big Buck Bunny");
    Ok(())
}
