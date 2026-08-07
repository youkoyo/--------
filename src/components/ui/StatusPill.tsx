export type StatusTone = "neutral" | "success" | "warning" | "error";

export interface StatusPillProps {
  tone: StatusTone;
  label: string;
  detail?: string;
  onClick?: () => void;
}

function PillContent({ label, detail }: Pick<StatusPillProps, "label" | "detail">) {
  return (
    <>
      <span className="ui-status-dot" aria-hidden="true" />
      <span>{label}</span>
      {detail !== undefined && <span className="ui-status-detail">{detail}</span>}
    </>
  );
}

export function StatusPill({ tone, label, detail, onClick }: StatusPillProps) {
  const className = `ui-status-pill is-${tone}`;
  const content = <PillContent label={label} detail={detail} />;

  if (onClick !== undefined) {
    return (
      <button className={className} type="button" onClick={onClick}>
        {content}
      </button>
    );
  }

  return <span className={className}>{content}</span>;
}
