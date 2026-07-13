// Transient "turn N" toast on every turn advance, like the TS TurnsCounter:
// appears top-center, disappears after a moment.

import { useEffect, useRef, useState } from "react";
import { BevyStyle } from "bevy-react/jsx";
import { bevy } from "../bevy";
import { OrnateBox } from "../components/OrnateBox";
import { Colors, FontSizes } from "../theme";

const VISIBLE_MS = 2000;

export function TurnToast() {
  const [turn, setTurn] = useState<number | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  useEffect(() => {
    const off = bevy.on("game.turnChanged", ({ turn }) => {
      setTurn(turn);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => setTurn(null), VISIBLE_MS);
    });
    return () => {
      off();
      clearTimeout(timer.current);
    };
  }, []);

  if (turn === null) {
    return null;
  }
  return (
    <node style={rowStyle}>
      <OrnateBox contentStyle={contentStyle}>
        <text style={textStyle}>turn {turn}</text>
      </OrnateBox>
    </node>
  );
}

const rowStyle: BevyStyle = {
  positionType: "absolute",
  top: 60,
  left: 0,
  right: 0,
  justifyContent: "center",
  flexDirection: "row",
};

const contentStyle: BevyStyle = {
  padding: { top: 6, bottom: 6, left: 20, right: 20 },
};

const textStyle: BevyStyle = {
  color: Colors.textDark,
  fontSize: FontSizes.title,
  fontWeight: "bold",
};
