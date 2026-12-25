import { useState } from "react";
import { Icon } from "../components/Icon";
import { useUi } from "../context";
import "./demo.css";

const TEXT = {
  en: { note: "Demo: simulated data", get: "Get AlterNet" },
  tr: { note: "Demo: örnek veriler", get: "AlterNet'i indir" },
};

export default function DemoNotice() {
  const { t, lang } = useUi();
  const [open, setOpen] = useState(true);
  if (!open) return null;
  return (
    <aside className="demo-notice">
      <span>{TEXT[lang].note}</span>
      <a href="https://github.com/onurbaydas/AlterNet/releases" target="_blank" rel="noreferrer">
        {TEXT[lang].get}
      </a>
      <button type="button" aria-label={t.common.dismiss} title={t.common.dismiss} onClick={() => setOpen(false)}>
        <Icon name="close" size={13} />
      </button>
    </aside>
  );
}
