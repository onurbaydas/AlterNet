import { useId, useState, type InputHTMLAttributes, type ReactNode } from "react";
import { useUi } from "../context";
import type { ApiError } from "../lib/api";
import { shortKey } from "../lib/address";
import { Icon, type IconName } from "./Icon";
import { Seal } from "./Seal";

export function IconButton({
  icon,
  label,
  onClick,
  disabled,
  pressed,
  filled,
  size,
}: {
  icon: IconName;
  label: string;
  onClick: () => void;
  disabled?: boolean;
  pressed?: boolean;
  filled?: boolean;
  size?: number;
}) {
  return (
    <button
      type="button"
      className="icon-button"
      aria-label={label}
      title={label}
      aria-pressed={pressed}
      disabled={disabled}
      onClick={onClick}
    >
      <Icon name={icon} filled={filled} size={size} />
    </button>
  );
}

interface FieldProps extends InputHTMLAttributes<HTMLInputElement> {
  label: string;
  note?: string;
  hint?: ReactNode;
  problem?: string | null;
}

export function Field({ label, note, hint, problem, ...input }: FieldProps) {
  const id = useId();
  const text = problem || hint;
  return (
    <div className="field">
      <label htmlFor={id}>
        {label}
        {note && <span className="note"> ({note})</span>}
      </label>
      <input id={id} aria-invalid={problem ? true : undefined} aria-describedby={text ? `${id}-hint` : undefined} {...input} />
      {text && (
        <p id={`${id}-hint`} className={problem ? "hint problem" : "hint"}>
          {text}
        </p>
      )}
    </div>
  );
}

export function SecretField(props: Omit<FieldProps, "type">) {
  const { t } = useUi();
  const [shown, setShown] = useState(false);
  return (
    <div className="secret">
      <Field {...props} type={shown ? "text" : "password"} />
      <button type="button" className="button quiet" aria-pressed={shown} onClick={() => setShown(!shown)}>
        {shown ? t.common.hide : t.common.show}
      </button>
    </div>
  );
}

export function Switch({
  label,
  hint,
  checked,
  disabled,
  onChange,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}) {
  const id = useId();
  return (
    <div className="switch-row">
      <div>
        <label htmlFor={id}>{label}</label>
        {hint && (
          <p className="hint" id={`${id}-hint`}>
            {hint}
          </p>
        )}
      </div>
      <input
        id={id}
        type="checkbox"
        role="switch"
        className="switch"
        aria-describedby={hint ? `${id}-hint` : undefined}
        checked={checked}
        disabled={disabled}
        onChange={(event) => onChange(event.target.checked)}
      />
    </div>
  );
}

/** A key, shortened for reading; the full address is in the tooltip and is what gets copied. */
export function Key({ address, seal = true }: { address: string; seal?: boolean }) {
  const { t, copy } = useUi();
  const uri = address.startsWith("alter://") ? address : `alter://${address}`;
  return (
    <span className="key">
      {seal && <Seal address={uri.slice(8)} size={16} />}
      <code title={uri}>{shortKey(address)}</code>
      <IconButton icon="copy" size={15} label={t.common.copyAddress} onClick={() => copy(uri)} />
    </span>
  );
}

export function Problem({ error, onRetry }: { error: ApiError; onRetry?: () => void }) {
  const { t } = useUi();
  const text = t.errors[error.code];
  return (
    <div className="notice warn" role="alert">
      <Icon name="alert" />
      <div>
        <strong>{text.title}</strong>
        <p>{text.body}</p>
        {error.message && <p className="technical">{error.message}</p>}
        {onRetry && (
          <button type="button" className="button" onClick={onRetry}>
            {t.common.retry}
          </button>
        )}
      </div>
    </div>
  );
}

export function Skeleton({ rows = 3 }: { rows?: number }) {
  const { t } = useUi();
  return (
    <div className="skeleton" role="status" aria-label={t.common.loading}>
      {Array.from({ length: rows }, (_, i) => (
        <span key={i} />
      ))}
    </div>
  );
}
