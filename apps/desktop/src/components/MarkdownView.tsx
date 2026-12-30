import React from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import mermaid from "mermaid";
import { Check, Copy } from "lucide-react";

function MermaidBlock({ code }: { code: string }) {
  const idRef = React.useRef(`mmd-${Math.random().toString(36).slice(2, 10)}`);
  const [svg, setSvg] = React.useState<string | null>(null);
  const [err, setErr] = React.useState<string | null>(null);

  React.useEffect(() => {
    let active = true;
    const isLight = document.documentElement.getAttribute("data-theme") === "light";
    mermaid.initialize({
      startOnLoad: false,
      theme: isLight ? "default" : "dark",
      securityLevel: "strict",
    });
    mermaid
      .render(idRef.current, code)
      .then((res) => {
        if (active) {
          setSvg(res.svg);
          setErr(null);
        }
      })
      .catch((e) => {
        if (active) setErr(String(e));
      });
    return () => {
      active = false;
    };
  }, [code]);

  if (err) {
    return (
      <pre
        className="overflow-x-auto rounded-lg p-3 font-mono text-[12px]"
        style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}
      >
        <code>{code}</code>
      </pre>
    );
  }
  if (!svg) {
    return (
      <div className="rounded-lg p-3 text-[12px]" style={{ backgroundColor: "var(--bg-elevated)", color: "var(--text-muted)" }}>
        Rendering Mermaid diagram…
      </div>
    );
  }
  return (
    <div
      className="my-2 overflow-x-auto rounded-xl p-3"
      style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}
      dangerouslySetInnerHTML={{ __html: svg }}
    />
  );
}

function CodeBlock({ className, children }: { className?: string; children: React.ReactNode }) {
  const [copied, setCopied] = React.useState(false);
  const lang = /language-(\w+)/.exec(className ?? "")?.[1] ?? "";
  const raw = String(children).replace(/\n$/, "");

  if (lang === "mermaid") return <MermaidBlock code={raw} />;

  return (
    <div
      className="my-2 overflow-hidden rounded-xl"
      style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}
    >
      <div
        className="flex items-center justify-between border-b px-3 py-1 text-[10.5px]"
        style={{ borderColor: "var(--border-subtle)", color: "var(--text-muted)" }}
      >
        <span className="font-mono uppercase">{lang || "text"}</span>
        <button
          type="button"
          onClick={() => {
            void navigator.clipboard.writeText(raw);
            setCopied(true);
            setTimeout(() => setCopied(false), 1500);
          }}
          className="inline-flex items-center gap-1 rounded px-1.5 py-0.5"
          style={{ color: "var(--text-secondary)" }}
        >
          {copied ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
          <span>{copied ? "Copied" : "Copy"}</span>
        </button>
      </div>
      <pre className="overflow-x-auto p-3 font-mono text-[12px] leading-relaxed">
        <code>{raw}</code>
      </pre>
    </div>
  );
}

export function MarkdownView({ content }: { content: string }) {
  return (
    <div className="crenel-md text-[13.5px] leading-relaxed">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        components={{
          code({ className, children, ...props }) {
            const isBlock = Boolean(className) || String(children).includes("\n");
            if (isBlock) return <CodeBlock className={className}>{children}</CodeBlock>;
            return (
              <code
                className="rounded px-1.5 py-0.5 font-mono text-[12px]"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  border: "1px solid var(--border-subtle)",
                  color: "var(--accent)",
                }}
                {...props}
              >
                {children}
              </code>
            );
          },
          pre({ children }) {
            return <>{children}</>;
          },
        }}
      >
        {content}
      </ReactMarkdown>
    </div>
  );
}
