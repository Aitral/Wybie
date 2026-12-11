import { BrutalButton } from "../../components/ui/BrutalPrimitives";
import { GarmentArtwork } from "../../components/ui/GarmentArtwork";
import type { Garment, OutfitProposal } from "../../types/api";

interface OutfitProposalCardProps {
  index: number;
  proposal: OutfitProposal;
  garments: Garment[];
  onJumpToScout: (query: string) => void;
}

export function OutfitProposalCard({
  index,
  proposal,
  garments,
  onJumpToScout,
}: OutfitProposalCardProps) {
  const pieces = proposal.garment_ids
    .map((id) => garments.find((g) => g.id === id))
    .filter((g): g is Garment => Boolean(g));

  return (
    <article className="brutal-card flex flex-col">
      <div className="bg-[#0A0A0A] text-[#FFFFFF] px-4 py-3 flex items-center justify-between gap-2">
        <span className="font-display text-base uppercase">
          LOOK 0{index + 1} · {proposal.title}
        </span>
        <div className="flex gap-1.5">
          {proposal.palette.map((hex, cIdx) => (
            <span
              key={`${hex}-${cIdx}`}
              className="w-4 h-4 border border-[#FFFFFF] inline-block"
              style={{ backgroundColor: hex }}
            />
          ))}
        </div>
      </div>

      <div className="drafting-grid border-b-2 border-[#0A0A0A] p-4 grid grid-cols-3 gap-2">
        {pieces.map((piece) => (
          <div key={piece.id} className="bg-[#FFFFFF] brutal-border p-2 text-center">
            <GarmentArtwork
              imageUrl={piece.image_url}
              name={piece.name}
              category={piece.category}
              colorHint={piece.colors[0]}
              compact
            />
            <div className="font-mono-tech text-[11px] font-bold uppercase mt-1 truncate">
              {piece.name}
            </div>
          </div>
        ))}
      </div>

      <div className="p-4 space-y-4 flex-1 flex flex-col justify-between">
        <p className="font-mono-tech text-xs leading-relaxed">
          {proposal.editorial_note}
        </p>
        {proposal.missing_piece_query ? (
          <div className="p-3 bg-[#ECECE8] brutal-border flex flex-wrap items-center justify-between gap-2">
            <div>
              <span className="font-mono-tech text-xs font-bold uppercase text-[#C92A2A] block">
                Pieza sugerida faltante
              </span>
              <span className="font-mono-tech text-xs font-bold">
                {proposal.missing_piece_query}
              </span>
            </div>
            <BrutalButton
              variant="accent"
              onClick={() => onJumpToScout(proposal.missing_piece_query ?? "")}
            >
              Buscar esta pieza
            </BrutalButton>
          </div>
        ) : (
          <div className="font-mono-tech text-xs font-bold uppercase text-[#555552]">
            100% armado con prendas de tu clóset
          </div>
        )}
      </div>
    </article>
  );
}
