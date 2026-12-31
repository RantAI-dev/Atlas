import { Check, Copy as CopyIcon } from "lucide-react";
import { useState } from "react";
import { Button } from "./Button";

/** A text that is made for a machine, and a button that copies it. */
export function Copy({ text, what }: { text: string; what: string }) {
  const [isCopied, setIsCopied] = useState(false);
  // A browser gives it only to a page on HTTPS or on this machine. The text can be selected all the same.
  const clipboard: Clipboard | undefined = navigator.clipboard;
  return (
    <span className="flex min-h-5 items-center justify-between gap-3">
      <span className="wrap-anywhere select-all font-mono text-note">{text}</span>
      {clipboard !== undefined && (
        <span className="-my-1.5">
          <Button
            look="quiet"
            icon={isCopied ? Check : CopyIcon}
            isIconOnly
            onClick={() =>
              void clipboard.writeText(text).then(
                () => setIsCopied(true),
                () => setIsCopied(false),
              )
            }
          >
            {isCopied ? "Copied" : `Copy ${what}`}
          </Button>
        </span>
      )}
    </span>
  );
}
