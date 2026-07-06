import { useEffect, useState } from "react";
import { useObservable } from "@/utils";
import { mapUi } from "@/ui/mapUi";
import { RawUnitIcon } from "./UnitIcon";

export function DraggedUnit() {
  const draggedUnit = useObservable(mapUi.draggedUnit$);
  const [mousePos, setMousePos] = useState({ x: 0, y: 0 });

  useEffect(() => {
    if (!draggedUnit) return;

    const handleMouseMove = (e: MouseEvent) => {
      setMousePos({ x: e.clientX, y: e.clientY });
    };

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        mapUi.stopDragging();
      }
    };

    document.addEventListener("mousemove", handleMouseMove);
    document.addEventListener("keydown", handleKeyDown);

    return () => {
      document.removeEventListener("mousemove", handleMouseMove);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [draggedUnit]);

  if (!draggedUnit) {
    return null;
  }

  return (
    <div
      className="fixed pointer-events-none z-50"
      style={{
        left: mousePos.x - 22,
        top: mousePos.y - 24,
      }}
    >
      <div className="relative">
        <RawUnitIcon
          type={draggedUnit.unitType}
          primaryColor={draggedUnit.colors.primary}
          secondaryColor={draggedUnit.colors.secondary}
          definitionId={draggedUnit.definitionId}
        />
        <div className="absolute -top-1 -right-1 bg-green-600 text-white text-xs font-bold rounded-full min-w-[20px] h-5 flex items-center justify-center px-1">
          ×{draggedUnit.carryingCount}
        </div>
      </div>
      <div className="absolute top-12 left-1/2 transform -translate-x-1/2 bg-gray-800 text-white text-xs px-2 py-1 rounded whitespace-nowrap">
        Left: drop all | Right: drop 1 | Ctrl+Left: drop 5
      </div>
    </div>
  );
}
