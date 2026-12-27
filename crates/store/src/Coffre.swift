import Foundation
import Security
import CryptoKit

// Le mot de passe générique peut être sauvegardé séparément via Trousseaux d’accès.
@_cdecl("evoli_key")
public func key(_ create: Int32, _ dst: UnsafeMutablePointer<UInt8>) -> Int32 {
    let identity: [String:Any] = [
        kSecClass as String:kSecClassGenericPassword,
        kSecAttrService as String:"local.evoli.coffre.v1",
        kSecAttrAccount as String:"Evoli"
    ]
    var query = identity
    query[kSecReturnData as String] = true
    var item: CFTypeRef?
    let status = SecItemCopyMatching(query as CFDictionary, &item)
    if status == errSecItemNotFound && create != 0 {
        let fresh = SymmetricKey(size:.bits256).withUnsafeBytes { Data($0) }
        var attrs = identity
        attrs[kSecAttrLabel as String] = "Evoli — clé de sauvegarde"
        attrs[kSecValueData as String] = fresh.base64EncodedData()
        let added = SecItemAdd(attrs as CFDictionary,nil)
        guard added == errSecSuccess || added == errSecDuplicateItem else {return added}
        return key(0,dst)
    }
    guard status == errSecSuccess else {return status}
    guard let encoded = item as? Data, let bytes = Data(base64Encoded:encoded), bytes.count == 32 else {return errSecDecode}
    bytes.copyBytes(to:dst,count:32)
    return 0
}

// CryptoKit génère un nonce à chaque écriture. Format combiné nonce, texte chiffré, tag.
@_cdecl("evoli_gcm")
public func gcm(_ seal:Int32, _ keyPtr:UnsafePointer<UInt8>, _ src:UnsafePointer<UInt8>,
                _ count:Int, _ dst:UnsafeMutablePointer<UInt8>, _ capacity:Int) -> Int32 {
    do {
        let key = SymmetricKey(data: Data(bytes:keyPtr,count:32))
        let data = Data(bytes:src,count:count)
        let header = Data("EVOLI001".utf8)
        let result:Data
        if seal != 0 {
            guard let box = try AES.GCM.seal(data,using:key,authenticating:header).combined else {return -1}
            result = header + box
        } else {
            guard data.starts(with:header) else {return -1}
            let box = try AES.GCM.SealedBox(combined:data.dropFirst(header.count))
            result = try AES.GCM.open(box,using:key,authenticating:header)
        }
        guard result.count == capacity else {return -1}
        result.copyBytes(to:dst,count:capacity)
        return 0
    } catch {return -1}
}
