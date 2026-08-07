import type { LucideIcon } from "lucide-react";

export interface IconButtonProps {
  label: string;
  icon: LucideIcon;
  onClick: () => void;
  pressed?: boolean;
  disabled?: boolean;
}

export function IconButton({
  label,
  icon: Icon,
  onClick,
  pressed,
  disabled,
}: IconButtonProps) {
  return (
    <button
      className="ui-icon-button"
      type="button"
      aria-label={label}
      aria-pressed={pressed}
      disabled={disabled}
      onClick={onClick}
    >
      <Icon aria-hidden="true" size={18} strokeWidth={1.8} />
    </button>
  );
}
