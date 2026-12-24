import { useEffect, useId, useRef, useState, type InputHTMLAttributes } from 'react';
import { Icon } from './Icon';

type Props = Omit<InputHTMLAttributes<HTMLInputElement>, 'type' | 'onChange' | 'value' | 'id'> & {
  label: string; value: string; onValue(value: string): void;
  /** The word on the button: Show password, Show key. */
  what?: string;
  /** Only for screen readers, where the place already says what it is. */
  quietLabel?: boolean;
};

/** A field for a password or a key, with a button that shows what was typed. It is hidden again when the form is sent. */
export function SecretField({ label, value, onValue, what = 'password', quietLabel, ...props }: Props) {
  const [shown, setShown] = useState(false);
  const id = useId();
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    // Browsers remember the text of a plain field, and password managers look for a hidden one.
    const form = input.current?.form;
    const hide = () => setShown(false);
    form?.addEventListener('submit', hide);
    return () => form?.removeEventListener('submit', hide);
  }, []);
  // The button is outside of the label, or its words would become part of the name of the field.
  return (
    <div className="field">
      <label htmlFor={id} className={quietLabel ? 'sr-only' : undefined}>{label}</label>
      <div className="secret">
        <input ref={input} id={id} className="input" autoCapitalize="none" autoCorrect="off" spellCheck={false} {...props} type={shown ? 'text' : 'password'} value={value} onChange={(e) => onValue(e.target.value)} />
        {/* The field keeps the focus, so the keyboard of a phone stays open. */}
        <button className="icon-btn" type="button" aria-controls={id} onPointerDown={(e) => e.preventDefault()} onMouseDown={(e) => e.preventDefault()} onClick={() => setShown(!shown)}>
          <Icon name={shown ? 'eye-off' : 'eye'} /><span className="sr-only">{(shown ? 'Hide ' : 'Show ') + what}</span>
        </button>
      </div>
    </div>
  );
}
