import Foundation
import Testing
@testable import MovieTrackerCore

// Swift Testing 的用例并发执行，每个断言按所在源码行单独输出。
private func object(_ value: Any) -> Any {
    if let v = value as? MovieStats.DayKey { return "\(v.month)-\(v.day)" }
    if let v = value as? OCRLine {
        return ["text": v.text, "x": v.box.minX, "y": v.box.minY,
                "width": v.box.width, "height": v.box.height] as [String:Any]
    }
    if let v = value as? GroundedTicket.CinemaNote {
        switch v {
        case .remembered(let s): return ["kind":"remembered","name":s]
        case .replaced(let s): return ["kind":"replaced","name":s]
        case .suggestion(let s): return ["kind":"suggestion","name":s]
        }
    }
    let mirror = Mirror(reflecting: value)
    switch mirror.displayStyle {
    case .optional: return mirror.children.first.map { object($0.value) } ?? NSNull()
    case .dictionary:
        var dict: [String:Any] = [:]
        for pair in mirror.children {
            let tuple = Array(Mirror(reflecting: pair.value).children)
            dict[object(tuple[0].value) as! String] = object(tuple[1].value)
        }
        return dict
    case .set: return mirror.children.map { String(describing: $0.value) }.sorted()
    case .collection: return mirror.children.map { object($0.value) }
    case .enum: return String(describing:value)
    case .struct, .tuple:
        var dict: [String:Any] = [:]
        for child in mirror.children { dict[child.label!] = object(child.value) }
        if let x = value as? MovieStats.YearOverYear {
            dict["countDelta"] = x.countDelta
            dict["countPercent"] = object(x.countPercent as Any)
            dict["spendDelta"] = x.spendDelta
            dict["spendPercent"] = object(x.spendPercent as Any)
        }
        if let x = value as? CinemaMerge { dict["id"] = x.id }
        if let x = value as? MatchReview { dict["id"] = x.id }
        if let x = value as? TitleFix { dict["id"] = x.id }
        return dict
    default: return value
    }
}

func capture(_ group: String, _ fields: [String:Any], line: Int = #line) {
    let root = URL(fileURLWithPath: ProcessInfo.processInfo.environment["EXCHANGE_DIR"]!)
    let file = root.appendingPathComponent("\(group)-\(line).json")
    let data = try! JSONSerialization.data(withJSONObject: fields.mapValues(object),options:.sortedKeys)
    try! data.write(to: file)
}

func captureCity(city:String,cinema:String,candidates:[CinemaLocation],line:Int = #line) -> CinemaLocation? {
    let selected = CinemaLocation.automatic(city:city,cinema:cinema,candidates:candidates)
    capture("city",["city":city,"cinema":cinema,"candidates":candidates,"expected":selected as Any],line:line)
    return selected
}

// 识票用例串行采集，同一行可能循环验证多种票面、币种和厅名。
private var ticketSampleIndex = 0
func captureTicket(_ text:String, lines:[OCRLine], knownRegions:[String]=[],
                   today:Date=Date(timeIntervalSince1970:1797638400)) -> TicketDraft {
    let result = TicketText.parse(text,lines:lines,knownRegions:knownRegions,today:today)
    let c = Calendar(identifier:.gregorian).dateComponents([.year,.month,.day],from:today)
    let date = String(format:"%04d-%02d-%02d",c.year!,c.month!,c.day!)
    ticketSampleIndex += 1
    capture("ticket",["text":text,"lines":lines,"knownRegions":knownRegions,"today":date,"expected":result],line:ticketSampleIndex)
    return result
}

func captureGround(_ draft:TicketDraft,records:[MovieRecord],aliases:TicketAliases=TicketAliases(),line:Int = #line)->GroundedTicket {
    let result = groundTicket(draft,known:KnownNames(records:records),aliases:aliases)
    capture("ground",["draft":draft,"records":records,"aliases":aliases,"expected":result],line:line)
    return result
}

func captureStats(records:[MovieRecord],year:Int?=nil,line:Int = #line) -> MovieStats {
    let stats = MovieStats(records: records,year:year)
    capture("stats",["records":records,"year":year as Any,"expected":stats],line:line)
    return stats
}

@Test func businessVectors() throws {
    let days = ["2019.11.14","2019.11.15","2026.04.19","2026.04.20"]
    let formats = formatOptions + ["2D/杜比全景声", "2D/DTS:X", "Dolby Cinema 2D/Dolby Atmos",
        "CINITY 3D/杜比全景声","杜比视界+全景声 2D","ＣＩＮＩＴＹ ＬＥＤ ２Ｄ", "IMAX 70mm 胶片", ""]
    for (i,s) in formats.enumerated() {
        let film = filmFormat(s)
        capture("film",["format":s, "film":film, "color":film.colorHex, "caption":film.caption],line:i)
    }
    for (i,s) in (specialHallOptions + ["杜比视界 + 全景声","杜比视界 杜比全景声厅","Dolby Vision + Atmos",
                 "CLED","杜比影院+I27","LD Plus","激光IMAX厅"," "]).enumerated() {
        let hall = specialHall(s)
        capture("hall",["special":s,"hall":hall as Any,"color":hall?.colorHex as Any],line:i)
    }
    for (i,s) in days.enumerated() {
        capture("logos",["date":s,"wanda":chainLogoName("万达",on:s)!,
               "formats":Dictionary(uniqueKeysWithValues:FormatBrand.allCases.map{($0.rawValue,formatLogoName($0,on:s))})],line:i)
    }
    for (i,entry) in cinemaChains.enumerated(){
        let name = entry.keyword + "影城（万达广场店）"
        capture("chain",["cinema":name,"chain":cinemaChain(name),"slug":chainLogoName(entry.name)!],line:i)
    }
    let today = Calendar(identifier: .gregorian).date(from: DateComponents(year: 2026, month: 12, day: 17))!
    let ocr = "星海归途\n示例影城（测试广场店）"
    let prompt = TicketReader.prompt(today:today,ocrText:ocr)
    capture("prompts",["plain":TicketReader.prompt(today:today),"ocr":ocr,"hinted":prompt])
    for (i,p) in VisionProvider.all.enumerated() {
        let model = p.isCustom ? "custom-vl" : p.defaultModel
        let req = try TicketReader.chatRequest(baseURL:p.baseURL,apiKey:"key",model:model,
            jpeg:Data([0xff,0xd8]),prompt:prompt,temperature:TicketReader.temperatureLocked(model) ? 1 : 0.1)
        capture("provider",["id":p.id,"model":model,"url":req.url!.absoluteString,"body":String(decoding:req.httpBody!,as:UTF8.self)],line:i)
    }
}
