import { useNavigate } from "react-router-dom";
import { css } from "../../../styled-system/css";
import { Button } from "../../components/ui/Button";

export const TitlePage = () => {
  const navigate = useNavigate();
  return (
    <div
      className={css({
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        height: "100vh",
        backgroundColor: "#004400",
        color: "white",
        fontFamily: "sans-serif",
      })}
    >
      <h1 className={css({ fontSize: "3rem", marginBottom: "2rem", fontWeight: "bold" })}>
        OpenMahjong
      </h1>
      <div
        className={css({
          display: "flex",
          gap: "1rem",
          flexWrap: "wrap",
          justifyContent: "center",
        })}
      >
        <Button
          onClick={() => navigate("/game?mode=solo")}
          className={css({
            fontSize: "1.25rem",
            padding: "1rem 2rem",
            backgroundColor: "green.600",
            _hover: { backgroundColor: "green.700" },
          })}
        >
          1人打ち
        </Button>
        <Button
          onClick={() => navigate("/game?mode=vsai")}
          className={css({
            fontSize: "1.25rem",
            padding: "1rem 2rem",
            backgroundColor: "green.600",
            _hover: { backgroundColor: "green.700" },
          })}
        >
          4人打ち
        </Button>
      </div>
    </div>
  );
};
