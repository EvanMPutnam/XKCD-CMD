use std::fs::OpenOptions;
use std::io::{BufWriter, Write};

use clap::Parser;

const BASE_URL: &str = "https://xkcd.com";
const PREV_BUTTON_SELECTOR: &str = "a[rel=\"prev\"]";

#[derive(Parser, Debug)]
#[command(author = "Evan Putnam", version, about = "XKCD comic downloader")]
pub struct Args {
    /// Print line numbers
    #[arg(short, long)]
    export_all: bool,

    #[arg(short, long, required = true)]
    folder_path: String,
}

async fn download_image(url: &str, filename: &str) -> Result<(), Box<dyn std::error::Error>> {
    let response = reqwest::get(url).await?;
    let bytes = response.bytes().await?;
    tokio::fs::write(filename, &bytes).await?;
    Ok(())
}

async fn get_current_comic_number() -> Result<u32, Box<dyn std::error::Error>> {
    let comic_url = BASE_URL.to_string();
    let response = reqwest::get(comic_url).await?.text().await?;
    let document = scraper::Html::parse_document(&response);
    let list_selector = scraper::Selector::parse(PREV_BUTTON_SELECTOR)?;

    let list_element = document.select(&list_selector).next();
    match list_element {
        Some(v) => {
            let href_attr = v.attr("href").unwrap_or("");
            let prev_comic_number: u32 = href_attr.trim_matches('/').parse().unwrap_or(0);
            Ok(prev_comic_number + 1)
        }
        None => Err("Could not find previous comic link".to_string().into()),
    }
}

fn append_alt_text_to_file(
    alt_text: &str,
    filename: &str,
    comic_number: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    let file = OpenOptions::new().append(true).create(true).open(filename);
    let file = match file {
        Ok(f) => f,
        Err(e) => {
            println!("Error opening file {}: {}", filename, e);
            return Err(Box::new(e));
        }
    };
    let mut writer = BufWriter::new(file);
    writeln!(writer, "{}: {}", comic_number, alt_text)?;
    Ok(())
}

async fn export_single_comic(
    comic_number: u32,
    folder_path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let comic_url = format!("{}/{}", BASE_URL, comic_number);
    println!("Downloading comic from URL: {}", comic_url);

    let response = reqwest::get(comic_url).await?.text().await?;
    println!("Downloaded comic {} html.  Extracting image.", comic_number);

    let document = scraper::Html::parse_document(&response);
    let selector = scraper::Selector::parse("#comic img")?;

    let image_element = document.select(&selector).next();
    let image_element_value = match image_element {
        Some(v) => v,
        None => return Err("Value was missing".to_string().into()),
    };

    let alt_text = image_element_value.attr("alt");
    let src_attr = image_element_value.attr("src");

    if let Some(alt_text) = alt_text {
        match append_alt_text_to_file(alt_text, "comic_alt.txt", comic_number) {
            Ok(_) => println!("Appended alt text to file."),
            Err(e) => println!("Error appending alt text to file: {}", e),
        }
    } else {
        println!("Found image element, but no 'alt' attribute found.");
    }

    if let Some(src_attr) = src_attr {
        println!("Found image source: {}", src_attr);
        let src_path = "https:".to_string() + src_attr;
        let file_name = src_attr.split('/').last().unwrap_or("comic_image");
        let file_path = format!("{}/{}_{}", folder_path, comic_number, file_name);
        download_image(&src_path, &file_path).await?;
    } else {
        println!("Found image element, but no 'src' attribute found.");
    }

    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let current_comic_number = get_current_comic_number().await?;
    println!("Latest comic number: {}", current_comic_number);

    if args.export_all {
        for comic_number in 1..=current_comic_number {
            println!("Exporting comic number {}", comic_number);
            export_single_comic(comic_number, &args.folder_path).await?;
        }
        return Ok(());
    }

    export_single_comic(current_comic_number, &args.folder_path).await?;
    return Ok(());
}
