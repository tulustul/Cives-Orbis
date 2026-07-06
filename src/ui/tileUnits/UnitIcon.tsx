import { UnitChanneled, UnitGroupChanneled } from "@/shared";
import clsx from "clsx";
import { AtlasIcon } from "../components/AtlasIcon";
import { mapUi } from "../mapUi";
import { bridge } from "@/bridge";
import styles from "./UnitIcon.module.css";

type Props = {
  group: UnitGroupChanneled;
  unit: UnitChanneled;
  isSelected?: boolean;
};

export function UnitIcon({ group, unit, isSelected }: Props) {
  const isDragging = mapUi.isDragging;
  const draggedUnit = mapUi.draggedUnit;

  async function handleClick(e: React.MouseEvent) {
    e.stopPropagation();

    if (!isDragging) {
      // Start dragging
      const pickCount = e.button === 2 ? Math.ceil(unit.count / 2) : unit.count;
      const groupDetails = await bridge.units.getDetails(group.id);
      if (groupDetails) {
        mapUi.startDragging(unit, groupDetails, pickCount);
      }
    } else {
      // We're dragging - this should be handled by the group
      return;
    }
  }

  function handleContextMenu(e: React.MouseEvent) {
    e.preventDefault();
    handleClick(e);
  }

  const isBeingDragged = isDragging && draggedUnit?.unitId === unit.id;

  return (
    <div
      className={clsx(styles.wrapper, {
        [styles.isSelected]: isSelected,
        [styles.noMoves]: group.actionPointsLeft === 0,
        [styles.dragging]: isBeingDragged,
      })}
      onClick={handleClick}
      onContextMenu={handleContextMenu}
      onMouseDown={(e) => e.button === 2 && handleClick(e)}
    >
      <RawUnitIcon
        type={unit.type}
        primaryColor={group.colors.primary}
        secondaryColor={group.colors.secondary}
        definitionId={unit.definitionId}
      />
      {unit.count > 1 && (
        <div className="absolute -top-1 -left-1 bg-gray-600 text-white text-xs font-bold rounded-full w-5 h-5 flex items-center justify-center">
          {unit.count}
        </div>
      )}
      {(group.actionPointsLeft === 0 ||
        group.order === "skip" ||
        group.order === "sleep") && (
        <div
          className={`absolute -top-1 -right-1 w-3 h-3 rounded-full ${
            group.actionPointsLeft === 0 ? "bg-red-500" : "bg-blue-500"
          }`}
        />
      )}
    </div>
  );
}

type RawUnitIconProps = {
  type: string;
  primaryColor: string;
  secondaryColor: string;
  definitionId: string;
  scale?: number;
};
export function RawUnitIcon({
  type,
  primaryColor,
  secondaryColor,
  definitionId,
  scale = 0.5,
}: RawUnitIconProps) {
  return (
    <div className={styles.unit}>
      <AtlasIcon
        className={styles.icon}
        name={`unitBackground-${type}`}
        scale={scale}
        tint={primaryColor}
      />
      <AtlasIcon
        className={styles.icon}
        name={definitionId}
        scale={scale}
        tint={secondaryColor}
      />
    </div>
  );
}
