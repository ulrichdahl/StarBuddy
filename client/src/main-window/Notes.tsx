import { Fragment, type ReactNode } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";

/**
 * Release notes, written in Markdown on GitHub, as a page rather than the
 * raw text: `#` headings, `-`/`*` bullets, paragraphs, **bold**, `code` and
 * [links](https://…), which open in the browser. Built as elements, never as
 * HTML, so nothing in the notes can run.
 */
export function Notes({ text }: { text: string }) {
  const blocks: ReactNode[] = [];
  let list: string[] = [];
  let para: string[] = [];
  const flush = () => {
    if (para.length) blocks.push(<p key={blocks.length}>{inline(para.join(" "))}</p>);
    if (list.length)
      blocks.push(
        <ul key={blocks.length}>
          {list.map((item, i) => (
            <li key={i}>{inline(item)}</li>
          ))}
        </ul>,
      );
    para = [];
    list = [];
  };
  for (const raw of text.replace(/\r/g, "").split("\n")) {
    const line = raw.trim();
    const heading = /^#{1,6}\s+(.*)$/.exec(line);
    const bullet = /^[-*]\s+(.*)$/.exec(line);
    if (!line) {
      flush();
    } else if (heading) {
      flush();
      blocks.push(<h4 key={blocks.length}>{inline(heading[1])}</h4>);
    } else if (bullet) {
      if (para.length) flush();
      list.push(bullet[1]);
    } else if (list.length) {
      // A wrapped bullet goes on.
      list[list.length - 1] += ` ${line}`;
    } else {
      para.push(line);
    }
  }
  flush();
  return <div className="sb-notes">{blocks}</div>;
}

/** **bold**, `code` and [text](https://…) inside one line. */
function inline(text: string): ReactNode {
  const parts: ReactNode[] = [];
  const re = /\*\*(.+?)\*\*|`([^`]+)`|\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/g;
  let at = 0;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text))) {
    if (m.index > at) parts.push(text.slice(at, m.index));
    const key = parts.length;
    if (m[1] !== undefined) parts.push(<strong key={key}>{m[1]}</strong>);
    else if (m[2] !== undefined) parts.push(<code key={key}>{m[2]}</code>);
    else {
      const url = m[4];
      parts.push(
        <a key={key} href={url} onClick={(e) => (e.preventDefault(), void openUrl(url).catch(() => {}))}>
          {m[3]}
        </a>,
      );
    }
    at = re.lastIndex;
  }
  if (at < text.length) parts.push(text.slice(at));
  return parts.map((p, i) => <Fragment key={i}>{p}</Fragment>);
}
