export interface Link { address: string; kind: string; name: string }

const YOUTUBE = "Canal do YouTube";

/** Entende o que a pessoa colou: um @ do YouTube, um repositório do GitHub ou o endereço de um site. */
export function readLink(text: string): Link | null {
  const typed = text.trim();
  if (/^@[\p{L}\p{N}._-]{2,}$/u.test(typed)) return channel(typed);
  let url: URL;
  let parts: string[];
  try {
    url = new URL(/^https?:\/\//i.test(typed) ? typed : `https://${typed}`);
    parts = url.pathname.split("/").filter(Boolean).map(decodeURIComponent);
  } catch {
    return null;
  }
  if (!/^[^.\s]+(\.[^.\s]+)+$/.test(url.hostname) || url.username) return null;
  const host = url.host.replace(/^(www|m)\./, "");
  if (host === "youtu.be") return null;
  if (host === "youtube.com") {
    if (parts[0]?.startsWith("@")) return channel(parts[0]);
    // Vídeo solto não é uma fonte: só o canal dele.
    if (!["channel", "c", "user"].includes(parts[0]) || !parts[1]) return null;
    return { address: `${host}/${parts[0]}/${parts[1]}`, kind: YOUTUBE, name: parts[1] };
  }
  if (host === "github.com") {
    if (parts.length < 2) return null;
    const name = `${parts[0]}/${parts[1]}`;
    return { address: `${host}/${name}`.toLowerCase(), kind: "GitHub", name };
  }
  const path = url.pathname.replace(/\/+$/, "");
  return { address: host + path + url.search, kind: "RSS", name: host };
}

function channel(handle: string): Link {
  return { address: `youtube.com/${handle.toLowerCase()}`, kind: YOUTUBE, name: handle.slice(1) };
}
