using System.IO;
using System.Security.Cryptography;

namespace eLePhant.Classes;

public class CMARC4Tool
{
	private MemoryStream ms = new MemoryStream();

	private MARC4Managed arc4algo = new MARC4Managed();

	public static byte[] Decrypt(byte[] cipherData, byte[] key)
	{
		MemoryStream memoryStream = new MemoryStream();
		MARC4Managed mARC4Managed = new MARC4Managed();
		mARC4Managed.KeySize = key.Length * 8;
		mARC4Managed.Key = key;
		CryptoStream cryptoStream = new CryptoStream(memoryStream, mARC4Managed.CreateDecryptor(), CryptoStreamMode.Write);
		cryptoStream.Write(cipherData, 0, cipherData.Length);
		cryptoStream.Close();
		return memoryStream.ToArray();
	}

	public static byte[] Decrypt(byte[] cipherData, byte[] key, int discardBytes)
	{
		MemoryStream memoryStream = new MemoryStream();
		MARC4Managed mARC4Managed = new MARC4Managed();
		mARC4Managed.KeySize = key.Length * 8;
		mARC4Managed.Key = key;
		mARC4Managed.DiscardNBytes(discardBytes);
		CryptoStream cryptoStream = new CryptoStream(memoryStream, mARC4Managed.CreateDecryptor(), CryptoStreamMode.Write);
		cryptoStream.Write(cipherData, 0, cipherData.Length);
		cryptoStream.Close();
		return memoryStream.ToArray();
	}

	public static byte[] Encrypt(byte[] clearData, byte[] key)
	{
		MemoryStream memoryStream = new MemoryStream();
		MARC4Managed mARC4Managed = new MARC4Managed();
		mARC4Managed.KeySize = key.Length * 8;
		mARC4Managed.Key = key;
		CryptoStream cryptoStream = new CryptoStream(memoryStream, mARC4Managed.CreateEncryptor(), CryptoStreamMode.Write);
		cryptoStream.Write(clearData, 0, clearData.Length);
		cryptoStream.Close();
		return memoryStream.ToArray();
	}
}
