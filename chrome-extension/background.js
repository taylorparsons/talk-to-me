// Read with Piper — Chrome Extension Service Worker
// Sends selected text to the local Piper TTS Reader app via HTTP

const SERVER_URL = "http://127.0.0.1:7845";
const MAX_TEXT_LENGTH = 100000;
const REQUEST_TIMEOUT_MS = 5000;

// Register context menu item on extension install
chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({
    id: "read-with-piper",
    title: "Read with Piper",
    contexts: ["selection"],
  });
});

// Handle context menu clicks
chrome.contextMenus.onClicked.addListener((info, tab) => {
  if (info.menuItemId !== "read-with-piper") return;

  let text = info.selectionText || "";

  // Validate: non-empty, non-whitespace
  if (!text.trim()) {
    showNotification("No text selected", "Please select some text first.");
    return;
  }

  // Truncate if needed
  if (text.length > MAX_TEXT_LENGTH) {
    text = text.substring(0, MAX_TEXT_LENGTH);
    showNotification("Text truncated", "Selected text was truncated to 100,000 characters.");
  }

  // Send to local server
  sendToServer(text);
});

async function sendToServer(text) {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS);

  try {
    const response = await fetch(`${SERVER_URL}/speak`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ text }),
      signal: controller.signal,
    });

    clearTimeout(timeout);

    if (response.ok) {
      // Show playing badge
      chrome.action.setBadgeText({ text: "\u25B6" });
      chrome.action.setBadgeBackgroundColor({ color: "#4CAF50" });
    } else if (response.status === 400) {
      const data = await response.json().catch(() => ({}));
      if (data.error && data.error.includes("maximum length")) {
        showNotification(
          "Text too long",
          "Selected text is too long. Please select less text (max 100,000 characters)."
        );
      } else {
        showNotification("Invalid request", data.error || "The request was invalid.");
      }
      clearBadge();
    } else if (response.status === 503) {
      showNotification(
        "No voice models",
        "No voice models installed. Please add voice models to ~/.local/share/piper-reader/models/"
      );
      clearBadge();
    } else {
      showNotification(
        "Error",
        "An error occurred while sending text to Piper TTS Reader."
      );
      clearBadge();
    }
  } catch (error) {
    clearTimeout(timeout);
    // Connection refused, network error, or timeout
    showNotification(
      "App not running",
      "Piper TTS Reader is not running. Please start the app first."
    );
    clearBadge();
  }
}

function showNotification(title, message) {
  chrome.notifications.create({
    type: "basic",
    iconUrl: "icons/icon128.png",
    title: title,
    message: message,
  });
}

function clearBadge() {
  chrome.action.setBadgeText({ text: "" });
}
