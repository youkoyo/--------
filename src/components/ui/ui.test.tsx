import { fireEvent, render, screen } from "@testing-library/react";
import { Menu } from "lucide-react";
import { describe, expect, it, vi } from "vitest";

import { IconButton } from "./IconButton";
import { SegmentedControl } from "./SegmentedControl";
import { StatusPill } from "./StatusPill";

const displayModes = [
  { value: "original", label: "原文" },
  { value: "bilingual", label: "双语" },
] as const;

describe("UI primitives", () => {
  it("uses the supplied label for an icon-only button", () => {
    render(<IconButton label="打开目录" icon={Menu} onClick={vi.fn()} />);

    expect(screen.getByRole("button", { name: "打开目录" })).toBeVisible();
  });

  it("marks only the selected segment as pressed and reports a new choice", () => {
    const onChange = vi.fn();

    render(
      <SegmentedControl
        label="显示模式"
        value="original"
        options={displayModes}
        onChange={onChange}
      />,
    );

    expect(screen.getByRole("button", { name: "原文" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByRole("button", { name: "双语" })).toHaveAttribute(
      "aria-pressed",
      "false",
    );

    fireEvent.click(screen.getByRole("button", { name: "双语" }));
    expect(onChange).toHaveBeenCalledWith("bilingual");
  });

  it("exposes a clickable status pill as a button", () => {
    const onClick = vi.fn();

    render(
      <StatusPill
        tone="warning"
        label="翻译服务未配置"
        detail="前往设置配置 API"
        onClick={onClick}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: /翻译服务未配置/ }));
    expect(onClick).toHaveBeenCalledOnce();
  });
});
