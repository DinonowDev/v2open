import SwiftUI

/// Traffic and time left for a subscription group: a ring for data left, a ring for days left.
struct SubscriptionUsageView: View {
    @EnvironmentObject var model: Model
    let usage: SubscriptionUsage

    var body: some View {
        HStack(spacing: 10) {
            half(
                ring: UsageRing(
                    ratio: usage.remainingRatio,
                    color: color(usage.dataLevel, ok: C.cyan),
                    label: usage.unlimited ? "∞" : "\(usage.remainingPercent)%"
                ),
                title: usage.dataHeadline(model.t),
                detail: usage.dataDetail(model.t)
            )
            Rectangle().fill(C.line).frame(width: 1, height: 34)
            half(
                ring: UsageRing(
                    ratio: timeRatio,
                    color: color(usage.timeLevel, ok: C.speedUp),
                    label: usage.timeBadge
                ),
                title: usage.timeHeadline(model.t),
                detail: expiryDetail
            )
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .background(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .fill(tint.opacity(C.light ? 0.08 : 0.10))
        )
        .overlay(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .stroke(tint.opacity(0.22), lineWidth: 1)
        )
        .accessibilityElement(children: .combine)
    }

    private func half(ring: UsageRing, title: String, detail: String) -> some View {
        HStack(spacing: 9) {
            ring
            VStack(alignment: .leading, spacing: 2) {
                Mix(text: title, size: 13, weight: .semibold)
                    .lineLimit(1)
                    .minimumScaleFactor(0.75)
                if !detail.isEmpty {
                    Mix(text: detail, size: 11, color: C.muted)
                        .lineLimit(1)
                        .minimumScaleFactor(0.75)
                }
            }
            Spacer(minLength: 0)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// The time ring empties over the last 30 days; plans without expiry stay full.
    private var timeRatio: Double {
        if usage.noExpiry { return 1 }
        if usage.expired { return 0 }
        return min(1, Double(usage.secondsLeft) / Double(30 * 86_400))
    }

    private var expiryDetail: String {
        guard !usage.noExpiry, usage.expire > 0 else { return "" }
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: model.language)
        formatter.calendar = Calendar(identifier: model.fa ? .persian : .gregorian)
        formatter.dateStyle = .medium
        formatter.timeStyle = .none
        return formatter.string(from: Date(timeIntervalSince1970: TimeInterval(usage.expire)))
    }

    private var tint: Color { color(usage.level, ok: C.cyan) }

    private func color(_ level: SubscriptionUsage.Level, ok: Color) -> Color {
        switch level {
        case .ok: return ok
        case .warn: return C.pingWarn
        case .critical: return C.pingBad
        }
    }
}

/// Small progress ring with a centered label.
struct UsageRing: View {
    let ratio: Double
    let color: Color
    let label: String
    var size: CGFloat = 40

    var body: some View {
        ZStack {
            Circle().stroke(C.line, lineWidth: 4)
            Circle()
                .trim(from: 0, to: max(0.001, min(1, ratio)))
                .stroke(color, style: StrokeStyle(lineWidth: 4, lineCap: .round))
                .rotationEffect(.degrees(-90))
            Text(label)
                .font(.custom("Inter", size: label.count > 3 ? 10 : 11).weight(.bold))
                .foregroundStyle(C.text)
                .lineLimit(1)
                .minimumScaleFactor(0.6)
                .padding(4)
        }
        .frame(width: size, height: size)
        .environment(\.layoutDirection, .leftToRight)
    }
}
