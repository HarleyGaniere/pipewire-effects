import QtQuick
import QtQuick.Controls
import org.pwfx

// Frequency response of an equalizer. The curve is computed in Rust (Backend.eqResponse).
Canvas {
    id: graph

    property var effect: null
    property int selectedBand: -1
    signal bandClicked(int band)

    implicitHeight: 200
    antialiasing: true

    onEffectChanged: requestPaint()
    onSelectedBandChanged: requestPaint()
    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()

    readonly property real fMin: 20
    readonly property real fMax: 20000
    property var handles: []
    property real leftMargin: 34
    property real range: 12

    function xOf(f, plotW) { return leftMargin + plotW * Math.log(f / fMin) / Math.log(fMax / fMin) }

    function alpha(c, a) { return Qt.rgba(c.r, c.g, c.b, a) }

    MouseArea {
        anchors.fill: parent
        onClicked: (mouse) => {
            let best = -1, bestDist = 14
            for (let i = 0; i < graph.handles.length; ++i) {
                const h = graph.handles[i]
                if (!h) continue
                const d = Math.hypot(h.x - mouse.x, h.y - mouse.y)
                if (d < bestDist) { best = i; bestDist = d }
            }
            if (best >= 0)
                graph.bandClicked(best)
        }
    }

    onPaint: {
        const ctx = getContext("2d")
        ctx.reset()
        const pal = graph.palette
        const w = width, h = height
        const bottomMargin = 18, topMargin = 8, rightMargin = 10
        const plotW = Math.max(10, w - leftMargin - rightMargin)
        const plotH = Math.max(10, h - topMargin - bottomMargin)

        ctx.fillStyle = pal.base
        ctx.strokeStyle = pal.mid
        ctx.lineWidth = 1
        ctx.beginPath()
        ctx.roundedRect(0.5, 0.5, w - 1, h - 1, 3, 3)
        ctx.fill()
        ctx.stroke()

        if (!effect)
            return

        const samples = Math.max(64, Math.round(plotW))
        const r = JSON.parse(Backend.eqResponse(JSON.stringify({ preamp: effect.preamp, bands: effect.bands }),
                                                selectedBand, samples))
        let peak = 6
        for (const v of r.total) peak = Math.max(peak, Math.abs(v))
        range = Math.min(48, Math.ceil(peak / 6) * 6)
        const yOf = (db) => topMargin + plotH / 2 - Math.max(-range, Math.min(range, db)) / range * plotH / 2

        // Grid and labels
        ctx.font = Math.round(Qt.application.font.pixelSize > 0 ? Qt.application.font.pixelSize * 0.85 : 11) + "px sans-serif"
        ctx.lineWidth = 1
        ctx.fillStyle = alpha(pal.text, 0.6)
        for (const f of [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000]) {
            const x = Math.round(xOf(f, plotW)) + 0.5
            ctx.strokeStyle = alpha(pal.text, 0.12)
            ctx.beginPath(); ctx.moveTo(x, topMargin); ctx.lineTo(x, topMargin + plotH); ctx.stroke()
            const t = f >= 1000 ? (f / 1000) + "k" : String(f)
            const tw = ctx.measureText(t).width
            ctx.fillText(t, Math.min(Math.max(x - tw / 2, leftMargin), leftMargin + plotW - tw), h - 5)
        }
        const step = range > 24 ? 12 : 6
        for (let db = -range; db <= range + 0.01; db += step) {
            const y = Math.round(yOf(db)) + 0.5
            ctx.strokeStyle = alpha(pal.text, db === 0 ? 0.3 : 0.12)
            ctx.beginPath(); ctx.moveTo(leftMargin, y); ctx.lineTo(leftMargin + plotW, y); ctx.stroke()
            const t = String(db)
            ctx.fillText(t, leftMargin - ctx.measureText(t).width - 5, y + 4)
        }

        ctx.save()
        ctx.beginPath()
        ctx.rect(leftMargin, topMargin, plotW, plotH)
        ctx.clip()

        const xAt = (i) => leftMargin + plotW * i / (samples - 1)

        if (r.selected.length) {
            ctx.strokeStyle = alpha(pal.text, 0.45)
            ctx.lineWidth = 1.5
            ctx.setLineDash([4, 3])
            ctx.beginPath()
            for (let i = 0; i < r.selected.length; ++i)
                i ? ctx.lineTo(xAt(i), yOf(r.selected[i])) : ctx.moveTo(xAt(i), yOf(r.selected[i]))
            ctx.stroke()
            ctx.setLineDash([])
        }

        const hl = pal.highlight
        ctx.beginPath()
        for (let i = 0; i < r.total.length; ++i)
            i ? ctx.lineTo(xAt(i), yOf(r.total[i])) : ctx.moveTo(xAt(i), yOf(r.total[i]))
        ctx.lineTo(xAt(samples - 1), yOf(0))
        ctx.lineTo(xAt(0), yOf(0))
        ctx.closePath()
        ctx.fillStyle = alpha(hl, 0.18)
        ctx.fill()

        ctx.beginPath()
        for (let i = 0; i < r.total.length; ++i)
            i ? ctx.lineTo(xAt(i), yOf(r.total[i])) : ctx.moveTo(xAt(i), yOf(r.total[i]))
        ctx.strokeStyle = hl
        ctx.lineWidth = 2
        ctx.stroke()

        const hs = []
        for (let b = 0; b < r.handles.length; ++b) {
            const hd = r.handles[b]
            if (!hd) { hs.push(null); continue }
            const x = xOf(hd.freq, plotW), y = yOf(hd.db)
            hs.push({ x: x, y: y })
            const sel = b === selectedBand
            ctx.beginPath()
            ctx.arc(x, y, sel ? 5 : 4, 0, 2 * Math.PI)
            ctx.fillStyle = sel ? hl : pal.base
            ctx.fill()
            ctx.strokeStyle = hl
            ctx.lineWidth = 1.5
            ctx.stroke()
        }
        handles = hs
        ctx.restore()
    }
}
